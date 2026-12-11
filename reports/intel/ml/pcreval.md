# p_create evaluation — will the wallet CREATE a coin (before the create)

observation end 1796045461461 (newest CREATE seen; labels are censored there, not at 'now'). Feature set A = live transfer features (30); B = A + network / creator character as-of the funding (net_funder_creators_before, net_funder_coins_before, net_funder_closed_coins, net_funder_rug_share, net_funder_med_first_sell_s, net_funder_serial_max, net_recip_launches_before, net_recip_serial_24h, net_recip_rug_share, net_recip_closed_coins).

## Horizon H = 1 h: 583 positive episodes (created within H), 1761 negative episodes (hash sample, weight 100), dropped {"BOTH_POS_AND_NEG": 8, "CENSORED": 137, "CENSORED_GAP": 412, "DUPLICATE_KEY": 944, "NEG_RECIPIENT_CREATED": 3, "SAME_EPISODE": 130}

| features | AUC unseen funders (5-fold x 20, median [min-max]) | top-k precision (k = #positives) | AUC time split (newest 30 %) | AUC time split, funders never seen | newest 30 % top 50 | label-shuffle AUC (~0.5) |
|---|---|---|---|---|---|---|
| A transfer only | 0.841 [0.830-0.847] | 1.5 % (prior 0.33 %, lift 5x) | 0.801 (176 pos) | 0.793 (102 pos, unseen funders) | top-50 newest: 36 creators, precision 2.5 % | 0.487 |
| B + network / creator character | 0.873 [0.863-0.878] | 2.0 % (prior 0.33 %, lift 6x) | 0.858 (176 pos) | 0.835 (102 pos, unseen funders) | top-50 newest: 46 creators, precision 10.3 % | 0.473 |
| C = B + local network evidence (net_funder_own_launches, net_funder_creators_24h, net_funder_last_create_h, net_funder_none) | 0.894 [0.883-0.897] | 2.4 % (prior 0.33 %, lift 7x) | 0.894 (176 pos) | 0.886 (102 pos, unseen funders) | top-50 newest: 48 creators, precision 19.4 % | 0.472 |

## Horizon H = 6 h: 583 positive episodes (created within H), 0 negative episodes (hash sample, weight 100), dropped {"BOTH_POS_AND_NEG": 8, "CENSORED": 1096, "CENSORED_GAP": 1256, "DUPLICATE_KEY": 944, "NEG_RECIPIENT_CREATED": 4, "SAME_EPISODE": 87}

too few examples (< 30 per class): no claim
