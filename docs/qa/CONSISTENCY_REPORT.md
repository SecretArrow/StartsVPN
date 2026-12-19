# StarsVPN (STV) — Cross-Document Consistency Audit (Final QA Wave)

**Subagent:** 14 of 15 — final QA wave · **Date:** 2026-12-19 · **Scope:** consistency reconciliation across `docs/`, root `README.md`, `ROADMAP.md` · **Rule applied:** `docs/protocol/TRANSPORT_SPEC.md` is the normative wire spec; other documents cite it, never contradict it.

## 1. The five known inconsistencies — verified, then fixed

Each finding was verified by grep before editing. Only surgical edits were applied; no file was reformatted or rewritten.

### F1. Channel-key rekey limits (THREAT_MODEL.md §5.3 vs TRANSPORT_SPEC.md §4.1/§4.3)

TRANSPORT_SPEC is normative: rekey triggers at ≥ 0.75 × `EPOCH_PACKET_LIMIT` (2^32 packets) or ≥ 20 h epoch age. THREAT_MODEL's old "2^24 bytes / 24 hours" was drift from an earlier draft.

- **Before (docs/security/THREAT_MODEL.md, §5.3, key hierarchy, item 3):** "rekeyed after 2^24 bytes or 24 hours (whichever first) for forward secrecy"
- **After:** "rekeyed at the TRANSPORT_SPEC §4.1/§4.3 epoch limits — ≥ 0.75 × `EPOCH_PACKET_LIMIT` (2^32 packets) or ≥ 20 h epoch age, whichever first — for forward secrecy (the 2^24-byte / 24 h thresholds of earlier drafts remain a THREAT_MODEL-level conservative target, stricter than the wire spec)"
- **Also fixed (same wrong numbers duplicated in the TQ-05 register entry):** "rekeyed after 2^24 bytes or 24 h" → "rekeyed at the spec epoch limits (≥ 0.75 × `EPOCH_PACKET_LIMIT` = 2^32 packets, or ≥ 20 h epoch age; TRANSPORT_SPEC §4.1/§4.3)"

### F2. Default security profile (THREAT_MODEL.md §5.2/§7 vs TRANSPORT_SPEC.md §3.1)

TRANSPORT_SPEC §3.1 marks `PQ-Secure` as "Default." THREAT_MODEL wrongly called hybrid the default in three places.

- **Before (§5.2, downgrade protection, item 3):** "hybrid X25519+ML-KEM-768 is the *default*, and moving to PQ-only or back requires a signed client release"
- **After:** "PQ-Secure is the default profile (TRANSPORT_SPEC §3.1), with hybrid X25519+ML-KEM-768 offered as the compatibility mode during migration, and moving between profiles requires a signed client release, not a server-side flag"
- **Also fixed (TQ-02):** "hybrid X25519+ML-KEM-768 default so a KEM break alone does not break the channel" → "hybrid X25519+ML-KEM-768 as the compatibility mode so a KEM break alone does not break hybrid-mode channels"
- **Also fixed (§7 opening):** "Hybrid secure … is the default today, and PQ secure … is the destination state" → "Hybrid secure … is the compatibility mode offered during the transition window, and PQ secure … is the default profile (TRANSPORT_SPEC §3.1) that each client release enforces"

### F3. Protocol naming drift (ARCHITECTURE.md "STV-Wire" vs TRANSPORT_SPEC "STVP")

- **Before (docs/architecture/ARCHITECTURE.md, §3.1 heading only):** "### 3.1 VPN transport protocol (STV-Wire)"
- **After:** heading unchanged, plus a one-line naming note directly under it: "Protocol name: 'STVP' (StarsVPN Transport Protocol); earlier drafts used 'STV-Wire' — treat STVP as canonical."

### F4. FRAGMENT_INFO extension size (TRANSPORT_SPEC.md §2.6 prose vs its own field list)

u32 + u8 + u8 + u16 = 8 bytes; the prose said 7.

- **Before (§2.6 prose):** "`FRAGMENT_INFO` extension (type 0x01, 7 bytes: u32 `frag_id` …"
- **After:** "type 0x01, 8 bytes: u32 `frag_id` …"
- **Also fixed (§2.7 extensions table, same doc):** length column `7` → `8` for `FRAGMENT_INFO`, matching the corrected prose and the field list.

### F5. Root README protocol teaser ("STVP / STV-Wire")

Verified present (README.md line 98) and intentionally left as-is per audit instructions — the ARCHITECTURE.md naming note now explains the alias.

## 2. Link-integrity check (TASK B)

All relative `.md` links in root `README.md` (11 unique targets) and `ROADMAP.md` (11 unique targets) were extracted and checked for existence. **Result: 0 broken links; 0 fixes needed.** In-page anchors in README (`#current-status`, `#license`) are internal and valid.

Verified targets include `ROADMAP.md`, `SECURITY.md`, `docs/architecture/ARCHITECTURE.md`, `docs/architecture/REPO_LAYOUT.md`, `docs/feasibility/RATTLE_FEASIBILITY.md`, `docs/protocol/TEST_VECTORS_PLAN.md`, `docs/protocol/TRANSPORT_SPEC.md`, `docs/security/THREAT_MODEL.md`, `docs/tokenomics/ECONOMICS.md`, `docs/tokenomics/TOKENOMICS.md`, `docs/web/EXPLORER_MARKETPLACE_SPEC.md` — all resolve.

## 3. Cross-document constant agreement (TASK C)

Each constant was grepped across all markdown under `docs/`; every occurrence found states the same value.

| Constant | Value | Occurrences found (file:line) | Verdict |
|---|---|---|---|
| Max supply | 21,000,000 STV | TOKENOMICS.md:19,46,59; STAKING_SPEC.md:174,212; EXPLORER_MARKETPLACE_SPEC.md:232,359 | Agree |
| Provider-reward pool | 8,400,000 STV | STAKING_SPEC.md:126,168,174,212; EXPLORER_MARKETPLACE_SPEC.md:232,359; TOKENOMICS.md (allocation CHECK sums to 21M) | Agree |
| Stake tiers | 100 / 500 / 2,500 / 10,000 STV | STAKING_SPEC.md:35–38,211; TOKENOMICS.md:215 and tier table | Agree |
| Settlement split | 85/7/3/3/2 (8500/700/300/300/200 per 10⁴) | SETTLEMENT_SPEC.md:34,215,228; REPUTATION_SPEC.md:56,171; STAKING_SPEC.md:170; EXPLORER_MARKETPLACE_SPEC.md:303,330 | Agree |
| MAX_PACKET | 1400 B | TRANSPORT_SPEC.md:82,95,354,370,430; ANDROID_STATUS.md:17 | Agree |
| Inner MTU | 1280 | TRANSPORT_SPEC.md:97,98,135,440; ANDROID_STATUS.md:17,20 | Agree |
| Replay window | 1024 pkts | TRANSPORT_SPEC.md:142 (unrelated PADDING floor),292–299,360; ANDROID_STATUS.md:17 | Agree |
| Keepalive | 20 s | TRANSPORT_SPEC.md:355,432; ANDROID_STATUS.md:17 | Agree |
| Idle timeout | 90 s | TRANSPORT_SPEC.md:195,356; ANDROID_STATUS.md:17 | Agree |
| Metering tolerance | ±2% | REPUTATION_SPEC.md:49; SETTLEMENT_SPEC.md:170,173 | Agree |
| Exit timelock | 14 days | STAKING_SPEC.md:78,84,103; SETTLEMENT_SPEC.md:296,337 (14-day dispute window) | Agree |

**Table verdict: all constants agree across documents. No mismatches found.** One near-miss checked and cleared: TRANSPORT_SPEC.md:113 mentions a 2^24-packet *per-epoch cap for AES-256-GCM only* — that is a distinct AEAD-specific safety cap, not the channel rekey limit, so it does not conflict with F1.

## 4. Honesty audit

Greps run for "is deployed", "live network", "working VPN", "mainnet launch" (plus "not yet deployed"-style correct phrasing) across all markdown. **Verdict: PASS — no document claims deployed or working software.** Every hit is either a disclaimer or an explicitly hypothetical/planning statement:

- ROADMAP.md:6 — "**no software described here is deployed**, no testnet exists, the token does not exist, and no VPN functionality is operational today." (correct)
- ROADMAP.md:160 — "None of these scaffolds runs, and none constitutes working VPN software." (correct)
- README.md:81 — scaffolds "do not run, and none of them constitutes working VPN software." (correct)
- docs/web/EXPLORER_MARKETPLACE_SPEC.md:7,31 — "Nothing in this document is deployed or operational"; no surface may imply "capability (working VPN, live token, deployed network) that does not exist." (correct)
- docs/protocol/{REPUTATION,SETTLEMENT,STAKING,DISCOVERY}_SPEC.md:3 — "design documentation for software that does not exist yet. Nothing in this document is deployed, running, or authorized for mainnet." (correct)
- docs/architecture/ARCHITECTURE.md:561 — "Nothing in this section is deployed." (correct)
- docs/tokenomics/TOKENOMICS.md:131 — "735,000 STV **is deployed at TGE** as protocol-owned liquidity" describes a *planned future TGE event* in a section that is explicitly a plan; not a claim about current reality. Noted, acceptable in context.

## 5. Verdict

- 4 known inconsistencies fixed (8 surgical edits across 3 files; F5 left as intended).
- 0 broken links (11 + 11 checked, all resolve).
- All 11 audited constants agree across documents.
- Honesty audit passes: all status language remains "not deployed / design-only."
