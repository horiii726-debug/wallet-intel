mature labelled coins 691 (open / not mature: 8 censored, left out at every threshold, K20) -> 298 fundings (first create) -> 294 funding episodes (EP1: same recipient, consecutive transfers <= 600 s apart)

# mlrise — P(coin rises >= 2x with real liquidity), known before birth

data: 294 funding episodes, one example each (42 rose = base rate 14.3 %), 279 creators; features = creator's last clean funding (27)

(a) grouped 5-fold by creator x 20 shuffles (never-seen creators): AUC median 0.579 (min 0.520, max 0.635); top-20 % precision 21.4 % (CI 12.8-33.4 %, per shuffle n 59) vs base 14.3 %
(b) time split (train oldest 70 %, test newest 89 coins, 13 rose): AUC 0.397; top-20 % precision 1/18; l2 1
(c) label-shuffle control: AUC 0.464 (must be ~0.5)
(d) never-seen creators: top 20 % by score -> median liquid peak 1.00x, max 8.9x, >= 2x 12/58; rest -> median 1.05x, >= 2x 30/236

verdict: NO reliable signal yet

---

# mlrise — P(coin rises >= 3x with real liquidity), known before birth

data: 294 funding episodes, one example each (21 rose = base rate 7.1 %), 279 creators; features = creator's last clean funding (27)

(a) grouped 5-fold by creator x 20 shuffles (never-seen creators): AUC median 0.612 (min 0.521, max 0.706); top-20 % precision 13.2 % (CI 6.8-24.1 %, per shuffle n 59) vs base 7.1 %
(b) time split (train oldest 70 %, test newest 89 coins, 9 rose): AUC 0.444; top-20 % precision 1/18; l2 0.1
(c) label-shuffle control: AUC 0.526 (must be ~0.5)
(d) never-seen creators: top 20 % by score -> median liquid peak 1.05x, max 8.9x, >= 3x 5/58; rest -> median 1.04x, >= 3x 16/236

verdict: TOO FEW positives (< 30): no accuracy claim

---

# mlrise — P(coin rises >= 5x with real liquidity), known before birth

data: 294 funding episodes, one example each (11 rose = base rate 3.7 %), 279 creators; features = creator's last clean funding (27)

(a) grouped 5-fold by creator x 20 shuffles (never-seen creators): AUC median 0.521 (min 0.430, max 0.653); top-20 % precision 5.9 % (CI 2.2-15.1 %, per shuffle n 59) vs base 3.7 %
(b) time split (train oldest 70 %, test newest 89 coins, 4 rose): AUC 0.341; top-20 % precision 0/18; l2 1
(c) label-shuffle control: AUC 0.347 (must be ~0.5)
(d) never-seen creators: top 20 % by score -> median liquid peak 1.07x, max 8.9x, >= 5x 3/58; rest -> median 1.04x, >= 5x 8/236

verdict: TOO FEW positives (< 30): no accuracy claim

---

# mlrise — P(coin rises >= 10x with real liquidity), known before birth

data: 294 funding episodes, one example each (1 rose = base rate 0.3 %), 279 creators; features = creator's last clean funding (27)

(a) grouped 5-fold by creator x 20 shuffles (never-seen creators): AUC median 0.539 (min 0.488, max 0.580); top-20 % precision 0.0 % (CI 0.0-6.1 %, per shuffle n 59) vs base 0.3 %
(b) time split (train oldest 70 %, test newest 89 coins, 0 rose): AUC NaN; top-20 % precision 0/18; l2 0.01
(c) label-shuffle control: AUC 0.410 (must be ~0.5)
(d) never-seen creators: top 20 % by score -> median liquid peak 1.13x, max 8.6x, >= 10x 0/58; rest -> median 1.02x, >= 10x 1/236

verdict: TOO FEW positives (< 30): no accuracy claim

---

