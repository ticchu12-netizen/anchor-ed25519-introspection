//! # anchor-ed25519-introspection
//!
//! Read and verify Ed25519 signatures from the Solana instructions sysvar inside
//! an Anchor program. Pattern 2 sigverify-ix introspection.
//!
//! The Solana runtime cryptographically verifies the Ed25519 signature before
//! your handler runs (via the SigVerify precompile). This crate validates the
//! *structure* of the precompile call — single-signature, standard offsets,
//! same-instruction variant — and extracts the signer + message for your
//! semantic checks.
//!
//! ## Security
//!
//! The cross-instruction sigverify variant and non-standard offset layouts are
//! REJECTED. The upstream Ed25519 precompile lets the offsets header point
//! pubkey / signature / message at arbitrary bytes (including bytes in other
//! instructions). A naive parser that reads pubkey from `[16..48]` without
//! validating the offset table is exploitable: an attacker can place their own
//! valid (sig, pubkey, message) elsewhere in the ix data and stuff the
//! deceptive "expected" pubkey + message at the standard byte positions.
//! This crate validates `pk_offset == 16`, `sig_offset == 48`,
//! `msg_offset == 112`, and all `*_instruction_index == 0xFFFF` to prevent that.

use anchor_lang::prelude::*;

/// The Solana Ed25519 SigVerify precompile program ID.
pub const ED25519_PROGRAM_ID: Pubkey = pubkey!("Ed25519SigVerify111111111111111111111111111");

/// The Solana instructions sysvar account.
pub const IX_SYSVAR_ID: Pubkey = pubkey!("Sysvar1nstructions1111111111111111111111111");

/// Errors returned by this crate.
#[error_code]
pub enum SigVerifyIntrospectionError {
    #[msg("Instruction at the given index is not from the Ed25519 SigVerify precompile.")]
    WrongProgram,
    #[msg("Sigverify instruction must contain exactly one signature.")]
    WrongSignatureCount,
    #[msg("Sigverify instruction data is malformed (header / offsets / bounds).")]
    MalformedHeader,
    #[msg("Sigverify instruction references another instruction (cross-ix variant rejected).")]
    UnexpectedInstructionIndex,
    #[msg("Sigverify offsets do not match the standard Ed25519Program layout (pk=16, sig=48, msg=112).")]
    MalformedOffsets,
    #[msg("Signer pubkey did not match the expected authority.")]
    UnexpectedSigner,
    #[msg("Could not load instruction at the given index from the instructions sysvar.")]
    InstructionLoadFailed,
}

/// A parsed Ed25519 attestation read out of the instructions sysvar.
pub struct AttestedMessage {
    pub signer: Pubkey,
    pub message: Vec<u8>,
}

// Standard layout produced by Ed25519Program::createInstructionWithPublicKey:
//   [0..2]      header: num_signatures (u8) + padding (u8)
//   [2..16]     SignatureOffsets struct (14 bytes)
//   [16..48]    public_key (32 bytes)
//   [48..112]   signature (64 bytes)
//   [112..]     message
const STANDARD_PUBKEY_OFFSET: u16 = 16;
const STANDARD_SIGNATURE_OFFSET: u16 = 48;
const STANDARD_MESSAGE_OFFSET: u16 = 112;
const SAME_INSTRUCTION_MARKER: u16 = u16::MAX;

/// Manually parse the Solana instructions sysvar at the given index.
/// Returns (program_id, instruction_data).
fn load_instruction_at_index(
    sysvar_account: &AccountInfo,
    target_index: usize,
) -> Result<(Pubkey, Vec<u8>)> {
    let data = sysvar_account
        .try_borrow_data()
        .map_err(|_| error!(SigVerifyIntrospectionError::InstructionLoadFailed))?;

    require!(data.len() >= 2, SigVerifyIntrospectionError::MalformedHeader);
    let num_instructions = u16::from_le_bytes([data[0], data[1]]) as usize;
    require!(
        target_index < num_instructions,
        SigVerifyIntrospectionError::InstructionLoadFailed
    );

    let offset_table_pos = 2 + target_index * 2;
    require!(
        offset_table_pos + 2 <= data.len(),
        SigVerifyIntrospectionError::MalformedHeader
    );
    let ix_offset =
        u16::from_le_bytes([data[offset_table_pos], data[offset_table_pos + 1]]) as usize;

    require!(
        ix_offset + 2 <= data.len(),
        SigVerifyIntrospectionError::MalformedHeader
    );
    let num_accounts = u16::from_le_bytes([data[ix_offset], data[ix_offset + 1]]) as usize;

    let accounts_section_size = num_accounts * 33;
    let after_accounts = ix_offset + 2 + accounts_section_size;
    require!(
        after_accounts + 32 <= data.len(),
        SigVerifyIntrospectionError::MalformedHeader
    );

    let mut pid_bytes = [0u8; 32];
    pid_bytes.copy_from_slice(&data[after_accounts..after_accounts + 32]);
    let program_id = Pubkey::from(pid_bytes);

    let data_len_offset = after_accounts + 32;
    require!(
        data_len_offset + 2 <= data.len(),
        SigVerifyIntrospectionError::MalformedHeader
    );
    let data_len =
        u16::from_le_bytes([data[data_len_offset], data[data_len_offset + 1]]) as usize;

    let ix_data_start = data_len_offset + 2;
    require!(
        ix_data_start + data_len <= data.len(),
        SigVerifyIntrospectionError::MalformedHeader
    );

    let ix_data = data[ix_data_start..ix_data_start + data_len].to_vec();

    Ok((program_id, ix_data))
}

/// Parse and validate the Ed25519 SigVerify instruction at the given index in
/// the instructions sysvar. Returns the signer pubkey and the signed message.
///
/// Errors if the instruction is malformed, multi-signature, cross-instruction,
/// or uses non-standard offsets.
pub fn read_ed25519_attestation(
    ix_sysvar: &AccountInfo,
    index: usize,
) -> Result<AttestedMessage> {
    let (program_id, data) = load_instruction_at_index(ix_sysvar, index)?;

    require_keys_eq!(
        program_id,
        ED25519_PROGRAM_ID,
        SigVerifyIntrospectionError::WrongProgram
    );

    // Header: num_sigs (1) + padding (1) + offsets struct (14) = 16 bytes minimum
    require!(data.len() >= 16, SigVerifyIntrospectionError::MalformedHeader);

    let num_signatures = data[0];
    require!(
        num_signatures == 1,
        SigVerifyIntrospectionError::WrongSignatureCount
    );

    // Parse offsets table (bytes 2..16)
    let off = 2usize;
    let sig_offset = u16::from_le_bytes([data[off],      data[off + 1]]);
    let sig_ix_idx = u16::from_le_bytes([data[off + 2],  data[off + 3]]);
    let pk_offset  = u16::from_le_bytes([data[off + 4],  data[off + 5]]);
    let pk_ix_idx  = u16::from_le_bytes([data[off + 6],  data[off + 7]]);
    let msg_offset = u16::from_le_bytes([data[off + 8],  data[off + 9]]);
    let msg_size   = u16::from_le_bytes([data[off + 10], data[off + 11]]);
    let msg_ix_idx = u16::from_le_bytes([data[off + 12], data[off + 13]]);

    // Reject cross-instruction sigverify variant — pubkey, sig, message must
    // all live in THIS instruction's data, not in some other ix's data.
    require!(
        sig_ix_idx == SAME_INSTRUCTION_MARKER
            && pk_ix_idx == SAME_INSTRUCTION_MARKER
            && msg_ix_idx == SAME_INSTRUCTION_MARKER,
        SigVerifyIntrospectionError::UnexpectedInstructionIndex
    );

    // Reject non-standard offsets. The precompile only verifies bytes the
    // offsets POINT TO. If we read pubkey from [16..48] but the offsets say
    // the verified pubkey was elsewhere, an attacker can spoof us by placing
    // their real (sig, pubkey, message) outside the standard positions and
    // putting the upgrade_authority pubkey + a fake message at [16..48] and
    // [112..]. Fix: require the offsets to match the standard layout that
    // Ed25519Program::createInstructionWithPublicKey produces.
    require!(
        pk_offset == STANDARD_PUBKEY_OFFSET
            && sig_offset == STANDARD_SIGNATURE_OFFSET
            && msg_offset == STANDARD_MESSAGE_OFFSET,
        SigVerifyIntrospectionError::MalformedOffsets
    );

    let data_len = data.len() as u16;
    require!(
        msg_offset
            .checked_add(msg_size)
            .map(|end| end <= data_len)
            .unwrap_or(false),
        SigVerifyIntrospectionError::MalformedOffsets
    );

    // Extract pubkey at the verified standard offset.
    let pk_start = pk_offset as usize;
    let mut pk_bytes = [0u8; 32];
    pk_bytes.copy_from_slice(&data[pk_start..pk_start + 32]);
    let signer = Pubkey::from(pk_bytes);

    // Extract message at the verified standard offset.
    let msg_start = msg_offset as usize;
    let msg_end = msg_start + msg_size as usize;
    let message = data[msg_start..msg_end].to_vec();

    Ok(AttestedMessage { signer, message })
}

/// Convenience wrapper around `read_ed25519_attestation` that asserts the
/// signer matches `expected_signer` and returns just the message bytes.
pub fn verify_ed25519_signer(
    ix_sysvar: &AccountInfo,
    index: usize,
    expected_signer: &Pubkey,
) -> Result<Vec<u8>> {
    let attestation = read_ed25519_attestation(ix_sysvar, index)?;
    require_keys_eq!(
        attestation.signer,
        *expected_signer,
        SigVerifyIntrospectionError::UnexpectedSigner
    );
    Ok(attestation.message)
}
