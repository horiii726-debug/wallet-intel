# Execution ML — is OUR trade profitable? (execml)

Followed coins 3605, traded (have a plan + entry) 3097, profitable 1120 (36.2 %), mean net +0.040. Rows weighted per dev. Features: dev_trades_known_log, dev_win_post, dev_mean_net, family_trades_known_log, family_win_post, last_dev_win, last_dev_loss, plan_s_log, plan_from_wallet, plan_from_family, launches_before_log, launches_24h_log, min_since_prev_log, dev_buy_sol_log.

| model | fold (train → test) | AUC | test trades | mean net ALL | top-30 % trades | top-30 % mean net | top-30 % profitable | profitable trades MISSED (below threshold) |
|---|---|--:|--:|--:|--:|--:|--:|--:|
| RULE | 1: 0–1238 → 1238–1858 | 0.529 | 620 | +0.077 | 193 | -0.016 | 42.5 % | 69.1 % |
| RULE | 2: 0–1858 → 1858–2477 | 0.557 | 619 | +0.015 | 317 | +0.019 | 42.3 % | 43.7 % |
| RULE | 3: 0–2477 → 2477–3097 | 0.591 | 620 | +0.010 | 237 | -0.019 | 43.0 % | 55.3 % |
| LOGIT | 1: 0–1238 → 1238–1858 | 0.599 | 620 | +0.077 | 215 | +0.154 | 54.4 % | 55.8 % |
| LOGIT | 2: 0–1858 → 1858–2477 | 0.632 | 619 | +0.015 | 245 | +0.059 | 49.8 % | 48.7 % |
| LOGIT | 3: 0–2477 → 2477–3097 | 0.617 | 620 | +0.010 | 245 | +0.010 | 45.3 % | 51.3 % |
| GBDT | 1: 0–1238 → 1238–1858 | 0.635 | 620 | +0.077 | 175 | +0.196 | 57.7 % | 61.9 % |
| GBDT | 2: 0–1858 → 1858–2477 | 0.617 | 619 | +0.015 | 222 | +0.069 | 49.5 % | 53.8 % |
| GBDT | 3: 0–2477 → 2477–3097 | 0.631 | 620 | +0.010 | 182 | +0.020 | 47.3 % | 62.3 % |

Chosen on folds 1–2 (top-30 % mean net minus all): **GBDT**. Last fold: top-30 % mean net +0.020 vs all +0.010, 182 trades. Shuffled-label GBDT AUC 0.484. Gate → **PASS: installed**

Limits: ~1 day of followed coins (walk-forward folds are hours, not days); block-1 entry (block 0 needs the slot-0 capture); dev = create fee payer.
