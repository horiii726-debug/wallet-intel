# F1 noise filter — removed / wrongly removed per rule (P3)

Offline, 0 RPC calls, `intel::f1::classify` (the same function the live path uses). Rows with status `ok` only.

- `data/intel/hist/hist_partial.tsv random negative`: 1773
- `data/intel/hist/hist_partial.tsv random positive`: 3
- `data/intel/pre/pre_partial.tsv creator-first positive`: 352

Config: min_fund 0.05 SOL, busy_prior_min 1000, bot_refill_prior_min 20, split_fresh_min 5, split_big 100 SOL.

Wrongly removed = a creator funding (positive) the rule drops. Noise removed = a random transfer whose recipient did NOT create. Positives come from a creator-first sample, negatives from random blocks (not the same population; read shares, not counts).

## 1. Size rule sweep (`min_fund_sol`)

| min SOL | creator fundings kept | random noise kept | random positives kept |
|---|---|---|---|
| 0.05 | 100.0 % [98.9, 100.0] (352/352) | 100.0 % [99.8, 100.0] (1773/1773) | 100.0 % [43.9, 100.0] (3/3) |
| 0.1 | 81.0 % [76.5, 84.7] (285/352) | 86.6 % [84.9, 88.1] (1535/1773) | 100.0 % [43.9, 100.0] (3/3) |
| 0.2 | 69.9 % [64.9, 74.4] (246/352) | 75.2 % [73.2, 77.2] (1334/1773) | 33.3 % [6.1, 79.2] (1/3) |
| 0.4 | 55.1 % [49.9, 60.2] (194/352) | 62.2 % [59.9, 64.4] (1103/1773) | 0.0 % [0.0, 56.1] (0/3) |
| 1 | 42.9 % [37.8, 48.1] (151/352) | 39.8 % [37.6, 42.1] (706/1773) | 0.0 % [0.0, 56.1] (0/3) |

## 2. Each rule alone (other rules off)

| rule | measurable rows (pos / noise) | noise removed | creator fundings wrongly removed |
|---|---|---|---|
| small (< 0.05 SOL) | 352 / 1773 | 0.0 % [0.0, 0.2] (0/1773) | 0.0 % [0.0, 1.1] (0/352) |
| infra split fresh (≥ 5 same amount to ≥ 5 fresh in one tx) | 352 / 1773 | 0.7 % [0.4, 1.3] (13/1773) | 0.3 % [0.1, 1.6] (1/352) |
| infra split big (≥ 100 SOL, ≥ 2 same) | 352 / 1773 | 0.0 % [0.0, 0.2] (0/1773) | 0.0 % [0.0, 1.1] (0/352) |
| program flow (inner / unsigned / swap tx) | 0 / 0 | - | - |
| bot refill (recipient ≥ 20 prior txs) | 352 / 1773 | 85.0 % [83.3, 86.6] (1507/1773) | 67.9 % [62.8, 72.6] (239/352) |
| FUNDER_BUSY (sender ≥ 1000 prior txs) — kept, no funder trail | 352 / 1773 | 71.6 % [69.5, 73.7] (1270/1773) | 71.0 % [66.1, 75.5] (250/352) |
| CEX withdrawals (`cex_list`) | 0 / 0 | not run: `cex_list` is empty (no exchange wallet with a source link yet) | - |
| non-wallet recipients (program / token accounts, PDAs) | 0 / 0 | not run: no recipient-owner field in the collected rows | - |
| return flows (back to collector / own family) | 0 / 0 | not run: needs the family graph (F3) | - |

### Bot-refill threshold sweep (recipient prior txs)

| recipient prior txs ≥ | noise removed | creator fundings wrongly removed |
|---|---|---|
| 1 | 91.1 % [89.7, 92.4] (1616/1773) | 75.3 % [70.5, 79.5] (265/352) |
| 5 | 88.7 % [87.1, 90.1] (1572/1773) | 72.4 % [67.6, 76.8] (255/352) |
| 20 | 85.0 % [83.3, 86.6] (1507/1773) | 67.9 % [62.8, 72.6] (239/352) |
| 50 | 81.2 % [79.3, 82.9] (1439/1773) | 65.3 % [60.2, 70.1] (230/352) |
| 100 | 77.7 % [75.7, 79.5] (1377/1773) | 0.0 % [0.0, 1.1] (0/352) |

## 3. All rules together (config values)

| verdict | creator fundings | random noise | random positives |
|---|---|---|---|
| Drop bot_refill | 67.9 % [62.8, 72.6] (239/352) | 85.0 % [83.3, 86.6] (1507/1773) | 100.0 % [43.9, 100.0] (3/3) |
| Drop infra_split_fresh | 0.3 % [0.1, 1.6] (1/352) | 0.7 % [0.4, 1.3] (13/1773) | 0.0 % [0.0, 56.1] (0/3) |
| Keep | 17.0 % [13.5, 21.3] (60/352) | 10.9 % [9.6, 12.5] (194/1773) | 0.0 % [0.0, 56.1] (0/3) |
| NoTrail FUNDER_BUSY | 14.8 % [11.4, 18.9] (52/352) | 3.3 % [2.6, 4.3] (59/1773) | 0.0 % [0.0, 56.1] (0/3) |

Kept after F1 (Keep + NoTrail): creator fundings 31.8 % [27.2, 36.9] (112/352), noise 14.3 % [12.7, 16.0] (253/1773) → enrichment ×2.23 (share of positives kept / share of noise kept).
