# Results so far (12 Dec 2026)

All numbers are on data **not** used for training: the newest part of the timeline. Ranges are 95 % bootstrap intervals, resampled by sender. Lower log-loss is better; AUC 0.5 = coin flip, 1.0 = perfect.

## 1. ML-1 live accuracy (`predeval`, real predictions vs what really happened)

A transfer is scored the moment it happens; we then check whether the recipient really created a coin.

| ML-1 probability ≥ | recipients | really created | precision [95 %] | lift vs random |
|---|--:|--:|---|--:|
| 0.05 | 4,679 | 272 | 5.8 % [5.2–6.5] | 13.4× |
| 0.1 | 2,124 | 192 | 9.0 % [7.9–10.3] | 20.9× |
| 0.3 | 364 | 99 | 27.2 % [22.9–32.0] | 62.9× |
| 0.5 | 114 | 56 | 49.1 % [40.1–58.2] | 113.5× |
| 0.7 | 48 | 29 | 60.4 % [46.3–73.0] (too few) | 139.6× |

**Warning time** (how long before the create the alert came):
- At p ≥ 0.3: median 261 s, 10th percentile 17 s, 90th percentile 1,820 s.
- 96 of 99 alerts came ≥ 3 s early, which is enough time to load the wallet into RAM.

## 2. ML-1 training run with the new SOP rules (12 Dec, 36 min)

**Data:**
- 9,207 rows: 1,403 created a coin, 7,804 did not.
- Test: 1,381 rows (172 creates).
- Final holdout: 1,382 rows (154 creates).

**Model comparison on test data:**

| Model | test log-loss | AUC | PR-AUC |
|---|--:|--:|--:|
| Installed (`p_create_gbdt_1797010419`) | **0.00841** | **0.864** | **0.168** |
| New tune, 44 features | 0.01108 | 0.846 | 0.120 |
| New tune + Isolation Forest | 0.01351 | 0.844 | 0.108 |

- **Leak check:** AUC 0.467 with shuffled labels. Inside 0.4–0.6, so no leak.
- **Final holdout:** new 0.00843 vs installed 0.00661 → not passed.
- **Decision: NOT installed.** The installed model stays.

**Training rules (A/B tests, Bonferroni-corrected):**

| Rule | test log-loss | change vs chosen model [95 %] | Result |
|---|--:|---|---|
| Recency weights, τ = 12 h | 0.00842 | [−0.00876, +0.00030] | Not significant |
| Recency weights, τ = 48 h | 0.00866 | [−0.00852, +0.00047] | Not significant |
| Drop 20 likely-wrong negatives | 0.01326 | [+0.00024, +0.00579] | Worse |

Recency weighting is close (PR-AUC 0.177–0.187 vs 0.120), but its interval still crosses 0 after the correction.

**Drift alarm: ON.** 12 features changed between training and the newest data:

| Feature | PSI | Why it moved |
|---|--:|---|
| `hour_sin` | 8.28 | Time of day: expected, the newest rows are from different hours |
| `log_sol` | 2.37 | Since 11 Dec there is no minimum SOL amount, so small transfers now come in. The model was trained before that |
| `n_same_in_tx` | 1.38 | Same cause as `log_sol` |
| `fan_out` | 0.93 | Same cause |

**Action:** retrain on data with no minimum (see OPEN_PROBLEMS item 6).

## 3. RAM guard (Algorithm 2 track record)

- 775 training coins. 205 have a sender track record (old coins already finished); 187 of those include our own simulated trades.
- The guard was chosen on old data (542 coins) and checked on new data (233 coins).

| Guard | passed | mean passed [95 %] | rejected | mean rejected [95 %] |
|---|--:|---|--:|---|
| Default: ≥ 2 old trades, mean ≤ 0 % | 204 | +11.6 % [−2.2, +25.4] | 29 | +5.6 % [−27.3, +38.5] |
| Search result: ≥ 3 old trades, mean ≤ −5 % | 215 | +10.7 % [−2.4, +23.8] | 18 | +13.0 % [−39.8, +65.7] |

**Shadow mode** (not blocking): too few rejected coins, and the rejected coins are not clearly worse.

## 4. ML-2 ("is our fast trade profitable?")

**Label.** Buy in block 0, take profit at 3.6×: sell 25 %, trail the rest 20 % below the peak, exit when the dev sells, costs 2 %.

**Data.** 116 test coins (27 profitable).

| Model | test log-loss | AUC |
|---|--:|--:|
| No model (base rate) | 0.62990 | 0.500 |
| Report card only | 0.64447 | 0.407 |
| + our trade track record | 0.64699 | 0.392 |

**Training rules (A/B):** every rule was worse. The cost-sensitive weighting (weight = |return|) gave log-loss 1.045, interval [+0.26, +0.52].

**Profit simulation on test:**

| Method | buys | mean profit per buy | 95 % |
|---|--:|--:|---|
| Buy every coin | 116 | +6.4 % | [−12.8, +29.3] |
| Model (threshold 0.328) | 96 | +12.0 % | [−9.9, +41.3] |

**Final holdout:**
- The model buys 99 coins at +11.5 %; buying all gives +15.3 %.
- Log-loss 0.705 vs 0.683 for no model.

**Decision: NOT installed.**
- ML-2 does not yet beat "buy everything".
- No result is significant, because there are too few coins with history.

## 5. Feature research (featlab, 11 Dec)

- Base ML-1: AUC 0.928, PR-AUC 0.132.
- Best with the research features: AUC 0.936, PR-AUC 0.165.
- Groups kept: R2 Hawkes, R3 timing, R10 sender age/activity, R12 recipient activity.

Details are in [RESEARCH.md](RESEARCH.md).

## 6. Algorithm 1 with no minimum and no dropping (11 Dec)

- **Before:** at a 0.1 SOL minimum, 75 of 213 creator fundings (35 %) were lost below the limit. Earlier minimums of 0.4 and then 0.1 SOL were already throwing away about 45 %.
- **Now:** nothing is dropped except Jito tips. About 5,800 candidates per minute are scored.
- **Capture load:** about 8–10 % CPU, with plenty of RAM (62 GB).

## Summary

| Part | Status |
|---|---|
| ML-1 | **Works.** At p ≥ 0.5 about half the alerts are right (113× better than random), about 4–7 min early |
| Algorithm 2 | Works but slow: about 7.6 senders/min with 2 Helius keys |
| ML-2 | **Not good enough yet.** Too few coins with a track record |
| RAM guard | Shadow mode |
| Execution | Simulated only |
