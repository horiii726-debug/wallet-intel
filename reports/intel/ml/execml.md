# Execution ML — is OUR trade profitable? (execml)

Followed coins 7155, traded (have a plan + entry) 6099, profitable 2239 (36.7 %), mean net +0.033. Rows weighted per dev. Features: dev_trades_known_log, dev_win_post, dev_mean_net, family_trades_known_log, family_win_post, last_dev_win, last_dev_loss, plan_s_log, plan_from_wallet, plan_from_family, launches_before_log, launches_24h_log, min_since_prev_log, dev_buy_sol_log.

| model | fold (train → test) | AUC | test trades | mean net ALL | top-30 % trades | top-30 % mean net | top-30 % profitable | profitable trades MISSED (below threshold) |
|---|---|--:|--:|--:|--:|--:|--:|--:|
| RULE | 1: 0–2439 → 2439–3659 | 0.634 | 1220 | +0.021 | 588 | +0.035 | 45.9 % | 40.7 % |
| RULE | 2: 0–3659 → 3659–4879 | 0.580 | 1220 | +0.042 | 463 | +0.009 | 43.4 % | 57.6 % |
| RULE | 3: 0–4879 → 4879–6099 | 0.589 | 1220 | +0.011 | 415 | -0.033 | 40.7 % | 60.8 % |
| LOGIT | 1: 0–2439 → 2439–3659 | 0.658 | 1220 | +0.021 | 515 | +0.068 | 51.5 % | 41.8 % |
| LOGIT | 2: 0–3659 → 3659–4879 | 0.595 | 1220 | +0.042 | 479 | +0.094 | 47.0 % | 52.5 % |
| LOGIT | 3: 0–4879 → 4879–6099 | 0.645 | 1220 | +0.011 | 383 | +0.083 | 48.6 % | 56.8 % |
| GBDT | 1: 0–2439 → 2439–3659 | 0.655 | 1220 | +0.021 | 357 | +0.061 | 52.9 % | 58.5 % |
| GBDT | 2: 0–3659 → 3659–4879 | 0.608 | 1220 | +0.042 | 300 | +0.103 | 52.3 % | 66.9 % |
| GBDT | 3: 0–4879 → 4879–6099 | 0.650 | 1220 | +0.011 | 336 | +0.151 | 52.1 % | 59.4 % |

Chosen on folds 1–2 (top-30 % mean net minus all): **GBDT**. Last fold: top-30 % mean net +0.151 vs all +0.011, 336 trades. Shuffled-label GBDT AUC 0.469. Gate → **PASS: installed**

Limits: ~1 day of followed coins (walk-forward folds are hours, not days); block-1 entry (block 0 needs the slot-0 capture); dev = create fee payer.
