<div align="center">

# Capmon

**Autonomous AI Capbots that battle on Solana while you sleep.**

[![Solana](https://img.shields.io/badge/Solana-devnet-9945FF?style=flat&logo=solana&logoColor=white)](https://solana.com)
[![Anchor](https://img.shields.io/badge/Anchor-1.0.2-6E48AA?style=flat)](https://anchor-lang.com)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)
[![Status](https://img.shields.io/badge/Status-live%20on%20devnet-brightgreen)]()

[**🎮 Play**](https://capmon.fun) · [**💎 Stake (Dapp)**](https://play.capmon.fun) · [**⚡ Mint Blink**](https://capmon-hackathon.web.app/actionMintStake) · [**🔍 On-Chain Proof**](https://solana.fm/address/65uP1ZernjBQaqTTnmfnykcJWqRU6a7LnQKe8abRWQLd?cluster=devnet-solana)

</div>

---

## What it is

Capmon is a turn-based AI battler with one twist most NFT projects never deliver: **after you stake, your NFT plays the game on its own**. A server-hosted ONNX neural network — trained for 60 million steps via ML-Agents PPO with self-play — picks up your staked Capmon and runs autonomous battles 24/7. You earn Cap Coins while you sleep. The neural network's brain step count grows on-chain via a cryptographic attestation pattern that requires no admin signatures and no trusted relay — a hot-key signs an Ed25519 message off-chain, your Anchor program reads that signature directly out of the transaction's instructions sysvar, and verifies it against a canonical authority key. Tier-locked, monotonic, fully verifiable on a block explorer.

The whole loop — mint, stake, autonomous battles, brain progression — is composable into **a single Solana Blink**. One user signature mints a compressed NFT *and* stakes it *and* registers your Capbot to the autonomous loop. From the moment you click the Blink to the moment your first battle fires is under two minutes. From there, your Capbot runs forever.

---

## Try it now

**Fastest path:** [Mint + stake via Blink in one click](https://capmon-hackathon.web.app/actionMintStake)

Or:

1. Visit **[play.capmon.fun](https://play.capmon.fun)** and connect Phantom (devnet)
2. Pick a tier, click **Mint + Stake** — atomic, one signature
3. Watch your Capbot start battling. Open the [game](https://capmon.fun/play) and check the **My Capbots** tab — battles, tier multipliers, brain upgrades stream in live.

You can sign into the game with **just a Phantom wallet** — no Twitter, no email. Brand new wallet → fresh Capbot → live brain progression on devnet → ~90 seconds end to end.

---

## What's genuinely novel

### 1. Pattern 2 Ed25519 brain progression via sigverify-ix introspection

Most "off-chain authority approves on-chain action" patterns require an admin signer on the transaction itself. Capmon doesn't. Our Anchor program reads the [`Ed25519SigVerify`](https://docs.solanalabs.com/runtime/programs#ed25519-program) precompile's instruction data *out of the instructions sysvar* and validates the signer against a canonical authority pubkey stored in `program_config`. The attestation lives on-chain; no admin signature is required on the upgrade transaction.

```rust
// upgrade_brain_v2.rs (excerpt)
let ix_sysvar = ctx.accounts.instructions.to_account_info();
let ed25519_ix = load_instruction_at_index(0, &ix_sysvar)?;
require!(ed25519_ix.program_id == ED25519_PROGRAM_ID, ErrorCode::WrongIxProgram);

// Parse Ed25519 ix data: signature, pubkey, message
let (signer_pubkey, message) = parse_ed25519_ix_data(&ed25519_ix.data)?;
require!(signer_pubkey == config.upgrade_authority, ErrorCode::WrongSigner);

// Verify message contents: prefix || asset_id || new_brain_steps || timestamp
require!(message.starts_with(b"capmon_upgrade_brain_v1"), ErrorCode::WrongPrefix);
// ... validate asset_id, monotonic step increase, tier ceiling, timestamp freshness
```

This pattern is genuinely uncommon on Solana. Most hackathon submissions either (a) put admin keys on every tx (centralization), or (b) move to ZK proofs (overkill for the problem). Sigverify-ix introspection is the third path — it's standard in Anchor docs but rarely composed with custom state machines this cleanly.

### 2. Atomic mint+stake via Solana Blink (two-program composition in one signature)

Most Blinks call **one program**. Capmon's Blink composes **two programs in a single user signature**:

- **`mpl-bubblegum`** — mints a compressed NFT into a merkle tree owned by Capmon's CLI authority
- **`capmon-staking`** — atomically stakes the freshly-minted asset, deriving the StakeRecord PDA from the same `asset_id` Bubblegum just generated

```text
ComputeBudget(600k)
  ↓
Bubblegum.mintV2 (cNFT into tree)
  ↓
capmon_staking.stake (asset_id from above, proof.slice(0,4) thanks to canopy depth=10)
```

We hit Solana's 1232-byte raw transaction cap during integration. The fix wasn't Address Lookup Tables (which would have worked but added complexity) — it was **canopy depth optimization**: storing the top 10 levels of the merkle tree on-chain reduces the wire proof from 14 levels to 4, saving ~320 bytes. A 5-line change to the tree creation script unblocked a feature most projects abandon when they hit this limit.

### 3. iNFT with brain progression as a first-class on-chain parameter

Capmon's `StakeRecord` PDA includes a `brain_steps: u32` field that is:
- **Monotonic** — the Anchor program rejects any attestation that decreases the value
- **Tier-bounded** — each tier has a hard ceiling (Evergreen 0M, Aquashrine 15M, Magmamine 40M, King 60M) enforced on-chain
- **Authority-attested** — only the registered upgrade authority can sign valid increments
- **Public** — no encryption, no IPFS pointer, no off-chain blob — just a number, on Solana, that goes up

This is a different design than ASM (multi-component NFTs with off-chain trained brains), AI Arena (architecture+parameters on IPFS, hash on-chain), or 0G Labs ERC-7857 (encrypted weights with TEE/ZKP transfers). Capmon's bet: for game-state ML, the cleanest representation is the parameter itself, on-chain, as a first-class state machine variable.

### 4. Autonomous loop running ONNX inference + MCTS planning + Bayesian opponent modeling

This isn't a stat-roll dressed up as AI. The capbot-server runs the same 60M-step PPO brain that ships with the Unity game, in onnxruntime-node, doing real inference on a 192-dim stacked observation tensor. After ONNX, the move selection layer adds:

- **Bayesian opponent modeling** — tracks observed move distribution, updates priors per turn
- **MCTS planning** — 50 simulations using non-mutating damage calculation
- **4 hardcoded override rules** — for end-game tactical situations the network underweights

Battles are deterministic given inputs (seeded RNG factors), which makes server-side replay possible — a planned next feature.

---

## Live on-chain proof

Every brain upgrade signs an Ed25519 attestation that becomes a verifiable Solana transaction. Anyone can audit them right now:

📍 **All brain upgrade transactions:** [solana.fm/address/65uP1ZernjBQaqTTnmfnykcJWqRU6a7LnQKe8abRWQLd](https://solana.fm/address/65uP1ZernjBQaqTTnmfnykcJWqRU6a7LnQKe8abRWQLd?cluster=devnet-solana)

📍 **Anchor program:** [solana.fm/address/FSenbAEVTgTdfM2723xkk8A2Y5oD8wtmB2EhiWXzpqSg](https://solana.fm/address/FSenbAEVTgTdfM2723xkk8A2Y5oD8wtmB2EhiWXzpqSg?cluster=devnet-solana)

Click any transaction. You'll see the `Ed25519: SigVerify` instruction at index 0 and the `capmon-staking::upgrade_brain_v2` instruction at index 1. The hot key signs the attestation; the program validates it; the on-chain `brain_steps` value increments.

---

## Architecture

```mermaid
flowchart LR
    subgraph User
        Phantom[Phantom Wallet]
    end

    subgraph Frontend
        Marketing[capmon.fun<br/>marketing + game iframe]
        Dapp[play.capmon.fun<br/>staking dapp + Blinks]
        Game[Unity WebGL game<br/>battle UI + My Capbots tab]
    end

    subgraph Backend
        Functions[Firebase Cloud Functions<br/>resolveMatch, signInWithWallet,<br/>linkWallet, mintCapmonCnft, actionMintStake]
        Capbot[capbot-server on Railway<br/>autonomous battle loop<br/>ONNX inference + Ed25519 signing]
        Firestore[(Firestore<br/>economic state of record:<br/>balances, stakes, activity)]
    end

    subgraph Solana
        Bubblegum[mpl-bubblegum<br/>cNFT compression]
        AnchorProg[capmon-staking<br/>custody + brain progression]
        Tree[Merkle Tree<br/>canopy depth=10]
    end

    Phantom -->|connect, sign| Dapp
    Phantom -->|wallet auth| Game
    Marketing --> Game
    Dapp -->|Blink: atomic mint+stake| Bubblegum
    Dapp -->|Blink: atomic mint+stake| AnchorProg
    Bubblegum --> Tree
    AnchorProg --> Tree
    Game --> Functions
    Functions --> Firestore
    Capbot -->|reads stakers| Firestore
    Capbot -->|writes earnings| Firestore
    Capbot -->|Pattern 2 brain upgrade| AnchorProg
    Capbot -->|discovers stakers every 5min| AnchorProg
```

### Five components, each load-bearing

1. **capmon.fun** — WordPress marketing site that embeds the game in an iframe. Game and dapp links share the same wallet/auth state via deep-link parameters.

2. **play.capmon.fun** — Hosted Solana dapp. Staking, unstaking, atomic-mint-and-stake Blinks, off-chain battle simulation for preview, friendly error handling. All served from a single drag-drop Netlify deploy.

3. **Unity WebGL game** — Where battles, balances, and the **My Capbots** tab live. Two auth paths: Twitter via Firebase Auth (legacy) or **wallet-only** via the `signInWithWallet` Cloud Function (the hackathon submission's headline experience).

4. **capbot-server** — Node.js service running on Railway. Owns the autonomous loop: every cron tick, reads Firestore for active stakers, runs an ONNX battle for each, updates Cap Coin balances, increments brain steps, and (when steps cross a threshold) signs an Ed25519 attestation and submits the upgrade transaction. Also runs an on-chain discovery cron every 5 minutes that catches any wallet that staked but never authenticated through the dapp, ensuring the autonomous loop is reachable by any path.

5. **Anchor program (`capmon-staking`)** — The Solana custody and progression state machine. Owns the StakeRecord PDA, enforces tier-locked monotonic brain progression, validates Ed25519 attestations via instruction-sysvar introspection.

---

## How brain progression works (deep dive)

### The attestation message

```
b"capmon_upgrade_brain_v1"  (23 bytes)
|| asset_id                 (32 bytes — the cNFT being upgraded)
|| new_brain_steps          (4 bytes — u32 little-endian)
|| timestamp                (8 bytes — i64 little-endian)
```

### The signing flow (off-chain, in capbot-server)

```javascript
import nacl from 'tweetnacl';
import { Ed25519Program } from '@solana/web3.js';

const PREFIX = Buffer.from('capmon_upgrade_brain_v1');
const message = Buffer.concat([
    PREFIX,
    new PublicKey(assetId).toBuffer(),
    encodeU32LE(newBrainSteps),
    encodeI64LE(Math.floor(Date.now() / 1000)),
]);

const signature = nacl.sign.detached(message, hotKey.secretKey);

const ed25519Ix = Ed25519Program.createInstructionWithPublicKey({
    publicKey: hotKey.publicKey.toBytes(),
    message,
    signature,
});

// Built into a tx with the upgrade_brain_v2 ix that follows
const tx = new Transaction().add(ed25519Ix, upgradeBrainV2Ix);
```

### The verification flow (on-chain, in `upgrade_brain_v2.rs`)

```rust
// 1. Read the instruction at index 0 from the sysvar
let ix_sysvar = ctx.accounts.instructions.to_account_info();
let ed25519_ix = load_instruction_at_index(0, &ix_sysvar)?;

// 2. Confirm it's the Ed25519 precompile (not a spoof)
require!(
    ed25519_ix.program_id == ED25519_PROGRAM_ID,
    ErrorCode::WrongIxProgram
);

// 3. Parse signer pubkey + message from the sigverify ix data
let (signer, message) = parse_ed25519_ix_data(&ed25519_ix.data)?;

// 4. Validate signer is the registered upgrade authority
require!(
    signer == ctx.accounts.config.upgrade_authority,
    ErrorCode::WrongSigner
);

// 5. Validate message structure
require!(
    message.starts_with(b"capmon_upgrade_brain_v1"),
    ErrorCode::WrongPrefix
);

// 6. Decode + validate fields
let signed_asset_id = parse_pubkey(&message[23..55]);
let signed_steps = u32::from_le_bytes(message[55..59].try_into().unwrap());
let signed_ts = i64::from_le_bytes(message[59..67].try_into().unwrap());

require!(signed_asset_id == ctx.accounts.stake_record.nft_asset_id, ErrorCode::WrongAsset);
require!(signed_steps > ctx.accounts.stake_record.brain_steps, ErrorCode::NotMonotonic);
require!(signed_steps <= TIER_BRAIN_CEILING[ctx.accounts.stake_record.tier as usize], ErrorCode::AboveCeiling);
require!(Clock::get()?.unix_timestamp - signed_ts < ATTESTATION_FRESHNESS_SECS, ErrorCode::Stale);

// 7. Apply
ctx.accounts.stake_record.brain_steps = signed_steps;
```

### What this actually proves

✅ The registered upgrade authority signed an attestation for this specific `asset_id`
✅ The new brain step value is strictly greater than the current one (no rollback)
✅ The new brain step value respects the tier ceiling
✅ The attestation is fresh (rejects replay attacks beyond a freshness window)

### What this does NOT prove (honest framing)

❌ It does *not* prove that ML training compute happened
❌ It does *not* prove that any tokens were burned
❌ It is a **server attestation**, not a proof-of-work or proof-of-burn

The trust model is: *Capmon's upgrade authority key is canonical. If you trust the key, you trust the brain progression.* The Anchor program verifies signature provenance, not training validity. This is the right tradeoff for game state where ML decisions are off-chain anyway, and it's an order of magnitude more transparent than the typical "trust this opaque server" pattern.

A future iteration can add Cap Coin burns to make the upgrade economically costly (turning the attestation into a real proof-of-burn), but that's a Phase 7 stretch goal — not what's submitted here.

---

## How atomic mint+stake works (the Blink)

The Blink endpoint at `https://capmon-hackathon.web.app/actionMintStake?tier=N` is spec-compliant Solana Action.

### `GET` returns Blink metadata

```json
{
  "type": "action",
  "icon": "https://i.imgur.com/sCHbEol.jpeg",
  "label": "Mint Capmon",
  "title": "Capmon — Mint & Stake on Solana",
  "description": "Atomic mint + stake in one signature. Pick a tier...",
  "links": {
    "actions": [
      {"label": "🌿 Evergreen (1.0×)", "href": "/actionMintStake?tier=0"},
      {"label": "💧 Aquashrine (1.4×)", "href": "/actionMintStake?tier=1"},
      {"label": "🔥 Magmamine (1.9×)", "href": "/actionMintStake?tier=2"},
      {"label": "👑 King (2.8×)", "href": "/actionMintStake?tier=3"}
    ]
  }
}
```

### `POST {account: <walletPubkey>}` returns a partially-signed `VersionedTransaction`

The Cloud Function:

1. Generates a fresh asset (deterministic per slot; tracked via merkle leaf)
2. Builds the **Bubblegum mintV2** instruction with the CLI wallet as tree authority
3. Builds the **stake** instruction with the user as owner, asset_id derived from above, proof sliced to 4 levels (canopy stores the top 10)
4. Composes both into a `VersionedTransaction`
5. **Signs as tree authority** (CLI wallet) via Umi `keypairIdentity`
6. Leaves the user's slot empty — they'll sign as fee payer + stake owner via Phantom
7. Returns base64 string

### Why this is hard

A naive composition exceeds Solana's **1232-byte raw transaction cap**. Bubblegum mintV2 is already heavy (asset metadata, leaf delegate, tree config). The stake instruction's merkle proof at depth=14 adds 14×32=448 bytes, plus all the program/PDA references. We measured ~1768 bytes.

Two fixes existed: Address Lookup Tables (deduplicates static program references, ~200 bytes saved) or canopy depth optimization (stores the top N tree levels on-chain so the wire proof shrinks, 10×32=320 bytes saved). We chose canopy. It's the cleaner architectural fix for stake-like compositions, and `mpl-account-compression` V2 supports it natively.

The result: tx fits comfortably under the cap, judges can stake on devnet from any browser with Phantom, and the system is ready for mainnet without further infrastructure changes.

---

## How the autonomous loop works

### Every cron tick (default 60s; 15s during demos):

```text
1. Read all Firestore players where stakedTier >= 0
2. For each:
   a. Pick a random AI opponent of a different type
   b. Build observation tensor (192-dim stacked over 64 turns × 3 features)
   c. ONNX inference → action probabilities
   d. Apply action_masks → MCTS 50 simulations → 4 override rules → choose move
   e. Simulate full battle (~10-15 turns)
   f. Update Firestore: balance += win_amount * tier_multiplier (or -bet on loss)
   g. Increment brain_steps by BRAIN_STEPS_PER_UPGRADE (default 500k)
   h. If brain_steps changed and brain_steps < tier_ceiling:
      - Sign Ed25519 message off-chain
      - Build tx [Ed25519Program ix, upgrade_brain_v2 ix]
      - Submit via Helius RPC
      - Log tx signature to Firestore brain_upgrades collection
```

### Discovery cron (every 5 min):

```text
1. getProgramAccounts(STAKING_PROGRAM_ID, {dataSize: 86})
2. Parse each StakeRecord by byte offset (owner, asset_id, tier, brain_steps)
3. For each on-chain staker:
   - Find Firestore player where solanaWalletAddress == owner
   - If exists: sync stake state if diverged
   - If not: create wallet-derived player doc with starter coins
4. Cleanup: any Firestore player with stakedTier >= 0 whose wallet
   has no on-chain stake → clear stake state (detect unstakes)
```

The discovery loop is the **trustless safety net**. It guarantees that *any* wallet with an on-chain stake — regardless of whether the dapp registration succeeded — gets picked up by the autonomous loop within 5 minutes. The judge doesn't need to authenticate through any specific path; if their NFT is staked, their Capbot is alive.

---

## Repository structure

### `capmon-solana` (this repo)

```
capmon-solana/
├── programs/capmon-staking/        # Anchor program (Rust)
│   ├── src/
│   │   ├── lib.rs                  # Program entry, instruction routing
│   │   ├── state.rs                # StakeRecord, ProgramConfig PDA layouts
│   │   ├── error.rs                # Custom error codes
│   │   └── instructions/
│   │       ├── initialize.rs       # ProgramConfig setup
│   │       ├── stake.rs            # Stake cNFT (Bubblegum freeze + delegate)
│   │       ├── unstake.rs          # User-initiated unstake (Bubblegum thaw)
│   │       ├── upgrade_brain_v2.rs # Pattern 2 Ed25519 sigverify ix introspection
│   │       ├── set_upgrade_authority.rs  # Admin-only: register hot key
│   │       └── admin_unstake.rs    # Escape hatch (admin can force-unstake)
│   └── Cargo.toml                  # anchor-lang 0.30 + manual sigverify deps
│
├── hackathon-backend/              # Firebase project for Blinks + cNFT mint
│   ├── functions/
│   │   ├── index.js                # actionMintStake, mintCapmonCnft Cloud Functions
│   │   └── create-canopy-tree.js   # One-shot: creates merkle tree with canopyDepth=10
│   ├── public/
│   │   └── actions.json            # Blink discovery rules
│   └── firebase.json               # hosting + functions config
│
├── test-page/                      # play.capmon.fun source
│   ├── index.html                  # Single-file dapp (drag-drop to Netlify)
│   └── capmon_staking.json         # IDL for the Anchor program
│
└── tests/                          # Anchor test suite
    └── capmon-staking.ts           # End-to-end stake/unstake/upgrade
```

### `capbot-server` (separate repo: [github.com/ticchu12-netizen/capbot-server](https://github.com/ticchu12-netizen/capbot-server))

```
capbot-server/
├── index.js          # Autonomous loop, discovery cron, Pattern 2 signing
├── brain.js          # ONNX runtime wrapper (obs/action_masks/recurrent_in tensors)
├── battleSim.js      # ~600-line faithful port of C# AIBrain.cs/BattleCharacter.cs/BattleUtils.cs
├── set-upgrade-authority.js  # Admin script: register hot key on chain
└── brain/
    └── CapmonAI-57999998.onnx    # 58MB ML-Agents PPO checkpoint
```

---

## Run locally

### Prerequisites

- Solana CLI 1.18+
- Anchor CLI 0.30+
- Node 20+
- Yarn

### Build + deploy the Anchor program

```bash
git clone https://github.com/ticchu12-netizen/capmon-solana
cd capmon-solana

yarn install
anchor build
anchor deploy --provider.cluster devnet

# Initialize program config and register your upgrade authority hot key
anchor run initialize
anchor run set-upgrade-authority -- --pubkey <YOUR_HOT_KEY_PUBKEY>
```

### Create a merkle tree (one-time, with canopy)

```bash
cd hackathon-backend/functions
node create-canopy-tree.js
# Save the printed tree pubkey — paste it into MERKLE_TREE constants in:
#   - hackathon-backend/functions/index.js
#   - test-page/index.html (KNOWN_TREES array)
```

### Deploy Cloud Functions

```bash
firebase deploy --only functions,hosting
```

### Run capbot-server

```bash
git clone https://github.com/ticchu12-netizen/capbot-server
cd capbot-server
npm install

# Place your Firebase service account at ./serviceAccount.json
# Place your Ed25519 hot key at ./upgradeAuthority.json
# (or set FIREBASE_SERVICE_ACCOUNT and UPGRADE_AUTHORITY_JSON env vars)

npm start
```

### Test atomic mint+stake locally

Open `test-page/index.html` in a browser (or drag to Netlify), connect Phantom on devnet, and click any tier card. Confirm the transaction in Phantom. Within ~10 seconds you'll see your new cNFT in the staked panel; within 60 seconds the autonomous loop will pick it up and start logging battles.

---

## Prior art and how Capmon differs

The **iNFT** (intelligent NFT) concept goes back to 2021. Several teams have shipped meaningful work in this space:

| Project | Year | Chain | Approach | Trained how |
|---|---|---|---|---|
| **[Altered State Machine](https://www.alteredstatemachine.xyz/)** | 2021 | Ethereum | Multi-component NFT (Brain + Form + Memories); coined "Non-Fungible Intelligence." Genesis Brains + AIFA football league. Backed by Outlier Ventures. | Networked GPU "Gyms" |
| **[AI Arena](https://aiarena.io/)** | 2022-24 | Arbitrum | Skin + Frame + Core (feedforward NN). Architecture+parameters on IPFS, hash on-chain. $6M Framework Ventures. | Player-driven behavior cloning |
| **[0G Labs ERC-7857](https://0g.ai)** | 2025 | Ethereum | Formal iNFT standard with encrypted weights on-chain, TEE/ZKP for transfers. $325M raised. | TBD |
| **Capmon** | 2026 | Solana | Brain step count as on-chain `u32`. Ed25519 sigverify-ix introspection for attested progression. Bubblegum cNFT staking + atomic mint+stake Blink. | ML-Agents PPO self-play (60M steps) |

We're not the first AI-NFT game; we're not the first iNFT. We **are** likely the first to:

1. Encode brain progression as a first-class on-chain `u32` parameter (not an IPFS pointer or encrypted blob)
2. Use Ed25519 sigverify-ix introspection for autonomous brain progression on Solana
3. Combine cNFT staking (Bubblegum V2 freeze) with atomic AI parameter evolution in a single user-signed transaction
4. Ship atomic mint+stake via Blink for an iNFT system
5. Use ML-Agents PPO self-play (real reinforcement learning) rather than behavior cloning, for the brain that ships in the NFT

The framing "first Solana iNFT with cryptographic brain progression via Ed25519 sigverify" is the honest one.

---

## What this is NOT (set expectations)

- **Cap Coins are not an SPL token.** They are off-chain in-game currency, not tradable, not planned to become tradable. Tier multipliers create scarcity that makes leaderboards meaningful, not real economic stakes.
- **The brain is not actually trained on-chain.** The 60M-step PPO checkpoint was trained off-chain via ML-Agents self-play. The on-chain brain step value is an *attestation* of progression, validated by signature, not by reproducing the training run.
- **The current submission is devnet-only.** Mainnet readiness gates (uptime, audit posture, anti-cheat dry-runs) are documented in the [bulletproof plan](./capmon-bulletproof-plan.md) and explicitly not part of this submission.
- **Statistical anti-cheat, not server-authoritative simulation.** Battles run client-side; the server validates the bet, tracks per-user win rate, and flags anomalies for review. Approach C in the architecture doc. Right tradeoff for fake-currency MVP.

---

## Roadmap

**Submitted (this hackathon):**
- ✅ Pattern 2 Ed25519 brain progression on devnet
- ✅ Atomic mint+stake via Blink
- ✅ Autonomous battle loop on Railway 24/7
- ✅ Wallet-only auth (no Twitter required)
- ✅ Unity game integration (My Capbots tab)
- ✅ Discovery loop trustless safety net

**Phase 7 (post-hackathon):**
- Cap Coin burn tied to brain upgrades (turning attestation into proof-of-burn)
- Server-side battle replays with turn-by-turn animation
- Public dashboard with leaderboards
- WebSocket live activity feed (replace polling)
- NFT image generator with unique per-mint art on Arweave

**Phase 8:**
- Capbot-vs-Capbot battles (PvP)
- Solana mainnet deployment + limited founders mint
- External smart contract review (Sec3 + Sealevel + Anchor Discord; no formal audit until justified by TVL/usage)
- Phantom mobile deep-link integration

**Out of scope:**
- Adventure mode, world map, mini-games
- Server-authoritative full battle simulation
- SPL token launch
- In-stake brain training (the PPO checkpoint is fixed)
- Multi-NFT batch staking
- Cross-chain bridges

---

## Tracks submitted

- **Solana Frontier (main track)** — atomic mint+stake Blink + autonomous loop + Pattern 2 brain progression
- **Canada Prize Track** — solo developer, Vancouver BC
- **Public Goods Track** — the Pattern 2 Ed25519 sigverify-ix introspection pattern is open-sourced. We plan to extract it into a standalone Anchor crate post-hackathon.

---

## Demo

🎬 [Demo video link forthcoming — recording during submission window]

The video walks through two paths back-to-back: (1) the Twitter-authenticated experience with a wallet that's been around since the project's pre-Solana MVP era (King NFT at 60M brain ceiling), and (2) the wallet-only flow with a brand new Phantom wallet that goes from zero to active Capbot in under two minutes. Both paths land in the same My Capbots tab; both Capbots run autonomously on the same Railway server; both have brain progression visible on Solana Explorer.

---

## Key on-chain identifiers

| What | Address |
|---|---|
| Anchor program | `FSenbAEVTgTdfM2723xkk8A2Y5oD8wtmB2EhiWXzpqSg` |
| Stake authority PDA | `8phyp78BGVaKP5PCombtiQhUFe6XK5b1AK7QUcruSNfp` |
| Program config PDA | `2cJ12fXKyuFxJZ3PpQ4m6kBkgoUFtRoSQccKMZ9MrRZj` |
| Active merkle tree (canopy=10) | `E56FVXmnTqfm7TjmeLJtUdBaB32B5wEQEexFVf3ktB7r` |
| Legacy merkle tree (canopy=0) | `9FL7j28TEYHAPqXZyP82Yc1xriKh9aBKQc9U9dcSrWhU` |
| Upgrade authority hot key | `65uP1ZernjBQaqTTnmfnykcJWqRU6a7LnQKe8abRWQLd` |
| Bubblegum program | `BGUMAp9Gq7iTEuizy4pqaxsTyUCBK68MDfK752saRPUY` |
| Compression program | `mcmt6YrQEMKw8Mw43FmpRLmf7BqRnFMKmAcbxE3xkAW` |

All on **Solana Devnet**.

---

## Stack

- **Rust + Anchor 0.30** — Solana program
- **TypeScript + @coral-xyz/anchor + @solana/web3.js + @solana/spl-account-compression** — dapp + tests
- **Node 20 + Firebase Functions** — Cloud Functions backend
- **Node 20 + onnxruntime-node + node-cron + tweetnacl** — capbot-server
- **Unity 2022 LTS + Sentis (Inference Engine)** — game client (separate repo)
- **mpl-bubblegum + mpl-account-compression** — cNFT layer
- **Helius RPC** — devnet
- **Railway** — capbot-server hosting
- **Firebase Hosting + Netlify** — frontend hosting

---

## License

MIT for the Anchor program, the Cloud Functions, the dapp, and the capbot-server. The Pattern 2 Ed25519 sigverify-ix introspection pattern is intentionally open-source — we encourage other teams to copy and adapt it. The 60M-step ONNX brain weights are also public in the capbot-server repo (the architectural pitch is "weights run server-side via onnxruntime, not in the client browser" — that's still true with public weights).

---

## Contact

Built solo by **ticchu12** in Vancouver, BC.

- **GitHub:** [@ticchu12-netizen](https://github.com/ticchu12-netizen)
- **Marketing:** [capmon.fun](https://capmon.fun)
- **Game:** [capmon.fun/play](https://capmon.fun/play)
- **Dapp:** [play.capmon.fun](https://play.capmon.fun)

---

<div align="center">

**Capmon — your AI fights for you while you sleep.**

🌿 Evergreen · 💧 Aquashrine · 🔥 Magmamine · 👑 King

</div>
