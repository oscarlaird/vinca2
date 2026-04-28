#!/usr/bin/env python3
"""
Numerically explore the optimal review schedule under a Gamma/Pareto exposure model.

Setup
-----
The item is relevant for a random lifetime L with Pareto tail exponent k, and while
relevant it is exposed according to a Poisson process with unknown rate lambda.

    lambda ~ Gamma(alpha, beta)   (shape/rate)
    L ~ Pareto(L_min, k)

After the nth exposure, observed at time t_n, the memory system keeps the item in
hot storage until the posterior predictive exposure hazard drops to

    rho = a / R

where a is the hot-storage cost per unit time and R is the cold miss cost.

Integrating out lambda and L gives the exact hazard for t >= t_n:

    h_n(t) = (m / (beta + t)) * A_n(t) / (I_n(t) + A_n(t)),

with

    m      = n + alpha
    A_n(t) = 1 / (k t^k (beta + t)^m)
    I_n(t) = integral_{t_n}^t L^{-(k+1)} (beta + L)^(-m) dL

The next optimal review time t_{n+1} is the unique solution of

    h_n(t_{n+1}) = rho.

This script computes that schedule numerically and prints evidence for the
"early exponential, late linear plateau" behavior.
"""

from __future__ import annotations

import argparse
import csv
import math
from dataclasses import dataclass
from typing import Callable


@dataclass(frozen=True)
class Model:
    alpha: float
    beta: float
    k: float
    rho: float

    @property
    def plateau_interval(self) -> float:
        return 1.0 / self.rho


def adaptive_simpson(
    f: Callable[[float], float],
    a: float,
    b: float,
    eps: float = 1e-10,
    max_depth: int = 20,
) -> float:
    if a == b:
        return 0.0
    if b < a:
        return -adaptive_simpson(f, b, a, eps=eps, max_depth=max_depth)

    fa = f(a)
    fb = f(b)
    c = 0.5 * (a + b)
    fc = f(c)
    whole = (b - a) * (fa + 4.0 * fc + fb) / 6.0

    def recurse(
        left: float,
        right: float,
        f_left: float,
        f_mid: float,
        f_right: float,
        estimate: float,
        depth: int,
    ) -> float:
        mid = 0.5 * (left + right)
        left_mid = 0.5 * (left + mid)
        right_mid = 0.5 * (mid + right)

        f_left_mid = f(left_mid)
        f_right_mid = f(right_mid)

        left_est = (mid - left) * (f_left + 4.0 * f_left_mid + f_mid) / 6.0
        right_est = (right - mid) * (f_mid + 4.0 * f_right_mid + f_right) / 6.0
        refined = left_est + right_est

        if depth <= 0 or abs(refined - estimate) <= 15.0 * eps:
            return refined + (refined - estimate) / 15.0

        return recurse(
            left,
            mid,
            f_left,
            f_left_mid,
            f_mid,
            left_est,
            depth - 1,
        ) + recurse(
            mid,
            right,
            f_mid,
            f_right_mid,
            f_right,
            right_est,
            depth - 1,
        )

    return recurse(a, b, fa, fc, fb, whole, max_depth)


def scaled_integrand(L: float, t: float, m: float, beta: float, k: float) -> float:
    log_value = (
        math.log(k)
        + k * (math.log(t) - math.log(L))
        + m * (math.log(beta + t) - math.log(beta + L))
        - math.log(L)
    )

    # The scaled form is used only to evaluate a positive integral. Extremely
    # large values simply mean the hazard is already far below the threshold.
    if log_value > 700.0:
        return math.exp(700.0)

    return math.exp(log_value)


def posterior_hazard(model: Model, n: int, t_n: float, t: float) -> float:
    if t < t_n:
        raise ValueError("Need t >= t_n.")

    m = n + model.alpha
    if t == t_n:
        scaled_integral = 0.0
    else:
        scaled_integral = adaptive_simpson(
            lambda L: scaled_integrand(L, t=t, m=m, beta=model.beta, k=model.k),
            t_n,
            t,
        )

    return (m / (model.beta + t)) / (1.0 + scaled_integral)


def early_phase_approx_next_time(model: Model, n: int, t_n: float) -> float:
    m = n + model.alpha
    factor = (m / (model.rho * model.beta)) ** (1.0 / model.k)
    return t_n * factor


def next_review_time(
    model: Model,
    n: int,
    t_n: float,
    rel_tol: float = 1e-10,
    max_expand: int = 200,
) -> float | None:
    start_hazard = posterior_hazard(model, n=n, t_n=t_n, t=t_n)
    if start_hazard <= model.rho:
        return None

    lo = t_n
    hi = max(t_n + 1e-6, t_n * 1.25)
    hazard_hi = posterior_hazard(model, n=n, t_n=t_n, t=hi)

    expand_steps = 0
    while hazard_hi > model.rho:
        hi = t_n + 2.0 * (hi - t_n)
        hazard_hi = posterior_hazard(model, n=n, t_n=t_n, t=hi)
        expand_steps += 1
        if expand_steps > max_expand:
            raise RuntimeError("Failed to bracket the review boundary.")

    for _ in range(200):
        mid = 0.5 * (lo + hi)
        hazard_mid = posterior_hazard(model, n=n, t_n=t_n, t=mid)
        if hazard_mid > model.rho:
            lo = mid
        else:
            hi = mid

        if hi - lo <= rel_tol * max(1.0, hi):
            return 0.5 * (lo + hi)

    return 0.5 * (lo + hi)


def build_schedule(model: Model, first_exposure_time: float, reviews: int) -> list[float]:
    if first_exposure_time <= 0.0:
        raise ValueError("first_exposure_time must be positive.")

    times = [first_exposure_time]
    while len(times) < reviews:
        n = len(times)
        t_n = times[-1]
        t_next = next_review_time(model, n=n, t_n=t_n)
        if t_next is None:
            break
        times.append(t_next)
    return times


def write_csv(path: str, times: list[float], model: Model) -> None:
    with open(path, "w", newline="", encoding="ascii") as fh:
        writer = csv.writer(fh)
        writer.writerow(
            [
                "n",
                "t_n",
                "interval",
                "ratio",
                "early_phase_prediction",
                "plateau_interval",
            ]
        )
        for idx, t_n in enumerate(times, start=1):
            if idx == 1:
                interval = ""
                ratio = ""
            else:
                interval = t_n - times[idx - 2]
                ratio = t_n / times[idx - 2]

            if idx < len(times):
                early = early_phase_approx_next_time(model, idx, t_n)
            else:
                early = ""

            writer.writerow(
                [
                    idx,
                    f"{t_n:.12f}",
                    interval if interval == "" else f"{interval:.12f}",
                    ratio if ratio == "" else f"{ratio:.12f}",
                    early if early == "" else f"{early:.12f}",
                    f"{model.plateau_interval:.12f}",
                ]
            )


def summarize_schedule(times: list[float], model: Model, preview_rows: int) -> str:
    lines: list[str] = []
    lines.append("Parameters")
    lines.append(
        f"  alpha={model.alpha}, beta={model.beta}, k={model.k}, rho={model.rho}, "
        f"plateau=R/a={model.plateau_interval:.6f}"
    )
    lines.append("")
    lines.append("Schedule")
    lines.append(
        "  n        t_n            interval       ratio         exact-next      early-approx"
    )

    shown = min(len(times), preview_rows)
    for idx in range(shown):
        n = idx + 1
        t_n = times[idx]
        interval = float("nan") if idx == 0 else t_n - times[idx - 1]
        ratio = float("nan") if idx == 0 else t_n / times[idx - 1]
        if idx + 1 < len(times):
            exact_next = times[idx + 1]
            early_next = early_phase_approx_next_time(model, n, t_n)
        else:
            exact_next = float("nan")
            early_next = float("nan")

        lines.append(
            f"  {n:2d}  "
            f"{t_n:12.6f}  "
            f"{interval:12.6f}  "
            f"{ratio:12.6f}  "
            f"{exact_next:12.6f}  "
            f"{early_next:12.6f}"
        )

    if len(times) > shown:
        lines.append("  ...")

    if len(times) >= 8:
        late_intervals = [times[i] - times[i - 1] for i in range(1, len(times))]
        tail = late_intervals[-5:]
        avg_tail = sum(tail) / len(tail)
        max_dev = max(abs(x - model.plateau_interval) for x in tail)
        lines.append("")
        lines.append("Late-phase diagnostics")
        lines.append(f"  final review time = {times[-1]:.6f}")
        lines.append(
            f"  last {len(tail)} intervals mean = {avg_tail:.6f} "
            f"(target plateau {model.plateau_interval:.6f})"
        )
        lines.append(f"  max deviation among those intervals = {max_dev:.6f}")

    return "\n".join(lines)


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Compute the optimal review schedule under the Gamma/Pareto model."
    )
    parser.add_argument("--alpha", type=float, default=1.0, help="Gamma shape")
    parser.add_argument("--beta", type=float, default=50.0, help="Gamma rate")
    parser.add_argument("--k", type=float, default=2.0, help="Pareto tail exponent")
    parser.add_argument(
        "--rho",
        type=float,
        default=0.02,
        help="Decision threshold rho = a / R",
    )
    parser.add_argument(
        "--first-exposure-time",
        type=float,
        default=1.0,
        help="Time of the first observed exposure",
    )
    parser.add_argument(
        "--reviews",
        type=int,
        default=120,
        help="Maximum number of exposures/reviews to compute",
    )
    parser.add_argument(
        "--preview-rows",
        type=int,
        default=12,
        help="Number of schedule rows to print",
    )
    parser.add_argument(
        "--csv",
        type=str,
        default="",
        help="Optional CSV output path",
    )
    return parser.parse_args()


def main() -> None:
    args = parse_args()
    model = Model(alpha=args.alpha, beta=args.beta, k=args.k, rho=args.rho)
    times = build_schedule(
        model=model,
        first_exposure_time=args.first_exposure_time,
        reviews=args.reviews,
    )

    print(summarize_schedule(times, model, preview_rows=args.preview_rows))

    if args.csv:
        write_csv(args.csv, times, model)
        print("")
        print(f"Wrote CSV to {args.csv}")


if __name__ == "__main__":
    main()
