#!/usr/bin/env python3
"""Forecast calibration, model-discrepancy, ordinal, and multi-source models.

Pure Python 3.12 standard library implementation (zero external dependencies)
so every model and retrospective evaluation is 100% deterministic and reproducible.

Convention throughout:
- x = -log(forecast_ratio)   (positive x means predicted speedup, e.g. ratio 0.97 -> x = +0.03046)
- y = -log(measured_ratio)   (positive y means realized speedup, negative y means regression/sign flip)
- Gate threshold g_pct (e.g. 3.0%) corresponds to y_gate = -log(1 - g_pct/100.0).
"""

from __future__ import annotations

import math
from dataclasses import dataclass
from typing import Callable


@dataclass(frozen=True)
class IdeaRecord:
    idea_id: str
    date_forecast: str
    date_i9: str
    started_utc: str
    recipe: str
    op_class: str               # "new" or "recombined"
    mechanism_family: str
    evidence_tier: str          # "paper_only", "count_or_sim", "vm_or_kernel", "prior_i9_component", "prior_i9_same_arm"
    x_pred: float               # -log(forecast_ratio)
    y_meas: float               # -log(measured_ratio)
    vm_x: float | None          # -log(vm_or_kernel_ratio) if available pre-i9
    stage_room_pct: float
    parent_ms: float
    actual_i9_min: float
    expect_i9_min: float
    adopted: int
    is_repeat: int
    is_x4_10t: int
    n_builds: int               # 1 or 2 (D/J collapsed to idea level)
    ci_se: float                # post-run measurement SE (ONLY for training fit, NEVER used at predict time)
    route: str = "decode_parallel_api"
    verdict: str = ""
    vm_ratio_scope: str = "none"  # "full_decode_vm", "stage_kernel", "callgrind_count", or "none"
    requires_recipe: str = "NONE"


PLANNED_OBS_SE = 0.008  # Pre-run planned observation SE (~1.5% 95% CI half-width); zero post-run leakage


@dataclass(frozen=True)
class Prediction:
    mean_y: float               # predicted -log(measured_ratio)
    scale: float                # predictive scale (sd or t-scale)
    df: float | None            # None -> Normal; float -> Student-t df
    rank_score: float           # score for ordinal ranking (higher = better)
    prob_fn: Callable[[float], float]  # gate_y -> P(Y >= gate_y)

    def prob_clear(self, gate_pct: float) -> float:
        y_gate = -math.log(1.0 - gate_pct / 100.0) if gate_pct > 0.0 else 0.0
        p = self.prob_fn(y_gate)
        return min(max(p, 1e-6), 1.0 - 1e-6)


# ---------- Exact pure-Python math helpers ----------

def norm_cdf(z: float) -> float:
    return 0.5 * (1.0 + math.erf(z / math.sqrt(2.0)))


def norm_pdf(z: float) -> float:
    return math.exp(-0.5 * z * z) / math.sqrt(2.0 * math.pi)


def student_t_cdf(t: float, df: float) -> float:
    """Exact Student-t CDF for small df via analytical closed forms or Simpson quadrature."""
    if df <= 0:
        return norm_cdf(t)
    if abs(df - 1.0) < 1e-9:
        return 0.5 + math.atan(t) / math.pi
    if abs(df - 2.0) < 1e-9:
        return 0.5 + t / (2.0 * math.sqrt(2.0 + t * t))
    if abs(df - 3.0) < 1e-9:
        s3 = math.sqrt(3.0)
        return 0.5 + (t / (s3 * (1.0 + t * t / 3.0)) + math.atan(t / s3)) / math.pi
    if df >= 60.0:
        return norm_cdf(t)
    sign = 1.0 if t >= 0 else -1.0
    at = abs(t)
    c = math.exp(math.lgamma(0.5 * (df + 1.0)) - math.lgamma(0.5 * df)) / math.sqrt(df * math.pi)
    n = 200
    h = at / n
    total = 0.0
    for i in range(n + 1):
        u = i * h
        val = c * (1.0 + (u * u) / df) ** (-0.5 * (df + 1.0))
        w = 1.0 if (i == 0 or i == n) else (4.0 if i % 2 == 1 else 2.0)
        total += w * val
    area = total * h / 3.0
    return 0.5 + sign * min(area, 0.5)


def survival_prob(mean: float, scale: float, gate_y: float, df: float | None = None) -> float:
    s = max(scale, 1e-5)
    z = (mean - gate_y) / s
    if df is None:
        return norm_cdf(z)
    return student_t_cdf(z, df)


def expected_positive_excess(mean: float, scale: float, gate: float, df: float | None = None) -> float:
    """Exact E[max(Y - gate, 0)] for additive-portfolio EVI with mandatory measurement.

    Unlike Best-Arm Knowledge Gradient (which pits candidate i against max_{j!=i} mu_j),
    composable optimizations in mibz2 compete against the adoption gate / baseline:
    - Normal: (mu - g) * Phi(z) + s * phi(z) where z = (mu - g) / s.
    - Student-t (df=3): (mu - g) * F_t3(z) + s * sqrt(3) / (pi * (1 + z^2/3)).
    """
    s = max(scale, 1e-6)
    z = (mean - gate) / s
    if df is not None and abs(df - 3.0) < 1e-9:
        tail_mean = math.sqrt(3.0) / (math.pi * (1.0 + (z * z) / 3.0))
        return max((mean - gate) * student_t_cdf(z, 3.0) + s * tail_mean, 0.0)
    return max((mean - gate) * norm_cdf(z) + s * norm_pdf(z), 0.0)


def knowledge_gradient_single(mu_i: float, mu_best_other: float, sig_tilde: float) -> float:
    """Exact 1D Normal Knowledge Gradient factor E[max(mu_i + sig_tilde*Z, mu_best_other)] - max(mu_i, mu_best_other).

    From Frazier, Powell, Dayanik (2009) and Poloczek, Wang, Frazier (2017) Section 3:
    h(a, b) = sig_tilde * (phi(z) + z * Phi(z)) where z = -|mu_i - mu_best_other| / sig_tilde.
    """
    if sig_tilde <= 1e-12:
        return 0.0
    z = -abs(mu_i - mu_best_other) / sig_tilde
    return sig_tilde * (norm_pdf(z) + z * norm_cdf(z))


def _solve_2x2(a11: float, a12: float, a22: float, b1: float, b2: float) -> tuple[float, float]:
    det = a11 * a22 - a12 * a12
    if abs(det) < 1e-12:
        return 0.0, 0.0
    return (a22 * b1 - a12 * b2) / det, (-a12 * b1 + a11 * b2) / det


def _solve_linear(A: list[list[float]], b: list[float]) -> list[float]:
    """Small dense Gaussian elimination with partial pivoting."""
    n = len(b)
    M = [row[:] + [b[i]] for i, row in enumerate(A)]
    for col in range(n):
        piv = max(range(col, n), key=lambda r: abs(M[r][col]))
        M[col], M[piv] = M[piv], M[col]
        if abs(M[col][col]) < 1e-12:
            continue
        inv = 1.0 / M[col][col]
        for j in range(col, n + 1):
            M[col][j] *= inv
        for r in range(n):
            if r != col and abs(M[r][col]) > 1e-15:
                f = M[r][col]
                for j in range(col, n + 1):
                    M[r][j] -= f * M[col][j]
    return [M[i][n] for i in range(n)]


# ---------- Base class & Models ----------

class ForecastModel:
    name: str = "base"

    def fit(self, train: list[IdeaRecord]) -> "ForecastModel":
        raise NotImplementedError

    def predict(self, rec: IdeaRecord) -> Prediction:
        raise NotImplementedError


class RawForecastModel(ForecastModel):
    """Uncalibrated forecast y_hat = x with empirical training RMSE as Normal SD."""
    name = "raw_forecast"

    def fit(self, train: list[IdeaRecord]) -> "RawForecastModel":
        if not train:
            self.sd = 0.03
        else:
            errs = [(r.y_meas - r.x_pred) ** 2 for r in train]
            self.sd = max(math.sqrt(sum(errs) / len(errs)), 0.01)
        return self

    def predict(self, rec: IdeaRecord) -> Prediction:
        m, s = rec.x_pred, self.sd
        return Prediction(m, s, None, m, lambda g, m=m, s=s: survival_prob(m, s, g, None))


class ZeroNullModel(ForecastModel):
    """Baseline predicting zero gain and global empirical gate base rates."""
    name = "zero_null"

    def fit(self, train: list[IdeaRecord]) -> "ZeroNullModel":
        self.ys = [r.y_meas for r in train]
        self.mean_y = sum(self.ys) / len(self.ys) if self.ys else 0.0
        self.sd = math.sqrt(sum((y - self.mean_y) ** 2 for y in self.ys) / len(self.ys)) if self.ys else 0.05
        return self

    def predict(self, rec: IdeaRecord) -> Prediction:
        ys = self.ys
        def pfn(g: float) -> float:
            k = sum(1 for y in ys if y >= g)
            return (k + 1.0) / (len(ys) + 2.0)
        return Prediction(0.0, max(self.sd, 0.01), None, 0.0, pfn)


class ClassBaseRateModel(ForecastModel):
    """Explicit stop-condition baseline from 02-implications-mibz2.md section 1.

    Uses ONLY the pre-readback class (new vs recombined), ignoring forecast magnitude.
    """
    name = "class_base_rate"

    def fit(self, train: list[IdeaRecord]) -> "ClassBaseRateModel":
        self.by_cls: dict[str, list[float]] = {"new": [], "recombined": []}
        self.all_ys: list[float] = []
        for r in train:
            self.by_cls.setdefault(r.op_class, []).append(r.y_meas)
            self.all_ys.append(r.y_meas)
        return self

    def predict(self, rec: IdeaRecord) -> Prediction:
        ys = self.by_cls.get(rec.op_class) or self.all_ys
        mean_y = sum(ys) / len(ys) if ys else 0.0
        sd = math.sqrt(sum((y - mean_y) ** 2 for y in ys) / len(ys)) if ys else 0.05
        def pfn(g: float, ys=ys) -> float:
            k = sum(1 for y in ys if y >= g)
            return (k + 1.0) / (len(ys) + 2.0)
        return Prediction(mean_y, max(sd, 0.01), None, mean_y, pfn)


class StageHeadroomModel(ForecastModel):
    """Baseline using only stage ideal-parts / cost-map headroom pct (no candidate forecast)."""
    name = "stage_headroom_only"

    def fit(self, train: list[IdeaRecord]) -> "StageHeadroomModel":
        if len(train) < 2:
            self.a, self.b, self.sd = 0.0, 0.002, 0.05
            return self
        xs = [r.stage_room_pct / 100.0 for r in train]
        ys = [r.y_meas for r in train]
        mx = sum(xs) / len(xs)
        my = sum(ys) / len(ys)
        sxx = sum((x - mx) ** 2 for x in xs) + 1e-4
        sxy = sum((x - mx) * (y - my) for x, y in zip(xs, ys))
        self.b = sxy / sxx
        self.a = my - self.b * mx
        self.sd = max(math.sqrt(sum((y - (self.a + self.b * x)) ** 2 for x, y in zip(xs, ys)) / len(ys)), 0.015)
        return self

    def predict(self, rec: IdeaRecord) -> Prediction:
        m = self.a + self.b * (rec.stage_room_pct / 100.0)
        s = self.sd
        return Prediction(m, s, None, rec.stage_room_pct, lambda g, m=m, s=s: survival_prob(m, s, g, None))


class FixedShrink040092Model(ForecastModel):
    """Literal forecast_shrink.py rule: slope 0.40 (new) / 0.92 (recombined), sd 0.0156 / 0.0108."""
    name = "shrink_fixed_040_092"

    def fit(self, train: list[IdeaRecord]) -> "FixedShrink040092Model":
        return self

    def predict(self, rec: IdeaRecord) -> Prediction:
        if rec.op_class == "recombined":
            slope, sd = 0.92, 0.0108
        else:
            slope, sd = 0.40, 0.0156
        m = slope * rec.x_pred
        return Prediction(m, sd, None, m, lambda g, m=m, s=sd: survival_prob(m, s, g, None))


class ShrinkOriginOLSModel(ForecastModel):
    """forecast_shrink.py functional form (OLS through origin per class), refitted strictly on train."""
    name = "shrink_origin_ols"

    def fit(self, train: list[IdeaRecord]) -> "ShrinkOriginOLSModel":
        self.params: dict[str, tuple[float, float]] = {}
        # Global fallback
        g_den = sum(r.x_pred ** 2 for r in train)
        g_slope = (sum(r.x_pred * r.y_meas for r in train) / g_den) if g_den > 1e-10 else 0.7
        g_sd = math.sqrt(sum((r.y_meas - g_slope * r.x_pred) ** 2 for r in train) / max(len(train), 1))
        self.global_param = (g_slope, max(g_sd, 0.012))

        for cls in ("new", "recombined"):
            sub = [r for r in train if r.op_class == cls]
            den = sum(r.x_pred ** 2 for r in sub)
            if len(sub) >= 2 and den > 1e-9:
                slope = sum(r.x_pred * r.y_meas for r in sub) / den
                sd = math.sqrt(sum((r.y_meas - slope * r.x_pred) ** 2 for r in sub) / len(sub))
                self.params[cls] = (slope, max(sd, 0.012))
            else:
                self.params[cls] = self.global_param
        return self

    def predict(self, rec: IdeaRecord) -> Prediction:
        slope, sd = self.params.get(rec.op_class, self.global_param)
        m = slope * rec.x_pred
        return Prediction(m, sd, None, m, lambda g, m=m, s=sd: survival_prob(m, s, g, None))


class AffineDiscrepancyModel(ForecastModel):
    """Affine model y = delta_c + beta_c * x + eps with ridge shrinkage (allows sign flips!)."""
    name = "affine_discrepancy"

    def fit(self, train: list[IdeaRecord]) -> "AffineDiscrepancyModel":
        self.params: dict[str, tuple[float, float, float]] = {}
        self.global_param = self._fit_sub(train, prior_b=0.75)
        for cls, pb in (("new", 0.65), ("recombined", 0.85)):
            sub = [r for r in train if r.op_class == cls]
            self.params[cls] = self._fit_sub(sub, prior_b=pb) if len(sub) >= 3 else self.global_param
        return self

    @staticmethod
    def _fit_sub(sub: list[IdeaRecord], prior_b: float) -> tuple[float, float, float]:
        if not sub:
            return 0.0, prior_b, 0.04
        # Mild L2 prior: delta ~ N(0, 0.05^2), beta ~ N(prior_b, 0.4^2)
        lam_a = 0.002 / (0.05 ** 2)
        lam_b = 0.002 / (0.40 ** 2)
        n = float(len(sub))
        sx = sum(r.x_pred for r in sub)
        sxx = sum(r.x_pred ** 2 for r in sub)
        sy = sum(r.y_meas for r in sub)
        sxy = sum(r.x_pred * r.y_meas for r in sub)
        a, b = _solve_2x2(n + lam_a, sx, sxx + lam_b, sy, sxy + lam_b * prior_b)
        resid = [(r.y_meas - (a + b * r.x_pred)) ** 2 for r in sub]
        sd = math.sqrt(sum(resid) / max(len(sub) - 1, 1))
        return a, b, max(sd, 0.015)

    def predict(self, rec: IdeaRecord) -> Prediction:
        a, b, sd = self.params.get(rec.op_class, self.global_param)
        m = a + b * rec.x_pred
        return Prediction(m, sd, None, m, lambda g, m=m, s=sd: survival_prob(m, s, g, None))


class KOHHierarchicalStudentTModel(ForecastModel):
    """Brynjarsdottir & O'Hagan (2014) inspired hierarchical Bayesian discrepancy model.

    Key theoretical features:
    - Explicitly separates simulator slope beta_c from additive model discrepancy delta_c.
    - Partial pooling via informative priors (prevents small-sample overfitting & sign collapse).
    - Separates structural discrepancy variance tau_c^2 from observation noise sigma_obs^2
      so uncertainty does NOT collapse to zero on extrapolation (B&O Section 4.2).
    - Heavy-tailed Student-t (df=3) predictive distribution to handle discrete sign-flips
      (D5, LB64, A2, prefault) AND upside surprises (frame-pool, forward-fallback).
    """
    name = "koh_hierarchical_t"

    def __init__(self, df: float = 3.0) -> None:
        self.df = df

    def fit(self, train: list[IdeaRecord]) -> "KOHHierarchicalStudentTModel":
        self.params: dict[str, tuple[float, float, float, float, float, float]] = {}
        self.global_param = self._fit_bayesian(train, prior_a=0.0, prior_b=0.75)
        for cls, pb in (("new", 0.65), ("recombined", 0.88)):
            sub = [r for r in train if r.op_class == cls]
            if len(sub) >= 3:
                self.params[cls] = self._fit_bayesian(sub, prior_a=0.0, prior_b=pb)
            else:
                self.params[cls] = self.global_param
        return self

    @staticmethod
    def _fit_bayesian(sub: list[IdeaRecord], prior_a: float, prior_b: float) -> tuple[float, float, float, float, float, float]:
        if not sub:
            return prior_a, prior_b, 0.04, 0.0025, 0.16, 0.0
        # Empirical Bayes 2-step: estimate residual variance tau^2 then compute posterior (a, b) & cov
        tau2 = 0.035 ** 2
        p_var_a = 0.03 ** 2
        p_var_b = 0.35 ** 2
        a, b = prior_a, prior_b
        cov00, cov01, cov11 = p_var_a, 0.0, p_var_b
        for _ in range(3):
            # Precision matrix = X^T W X + P0 where w_i = 1 / (tau2 + se_i^2)
            h00 = 1.0 / p_var_a
            h01 = 0.0
            h11 = 1.0 / p_var_b
            rhs0 = prior_a / p_var_a
            rhs1 = prior_b / p_var_b
            for r in sub:
                w = 1.0 / (tau2 + r.ci_se ** 2)
                h00 += w
                h01 += w * r.x_pred
                h11 += w * r.x_pred * r.x_pred
                rhs0 += w * r.y_meas
                rhs1 += w * r.x_pred * r.y_meas
            a, b = _solve_2x2(h00, h01, h11, rhs0, rhs1)
            det = max(h00 * h11 - h01 * h01, 1e-12)
            cov00, cov01, cov11 = h11 / det, -h01 / det, h00 / det
            # Empirical Bayes variance with n-2 df correction + mild inverse-gamma prior (pseudo-obs=2, s0=0.025)
            sq = [(r.y_meas - (a + b * r.x_pred)) ** 2 for r in sub]
            dof = max(len(sq) - 2, 1)
            emp_var = (sum(sq) + 2.0 * (0.025 ** 2)) / (dof + 2.0)
            tau2 = max(emp_var, 0.012 ** 2)
        return a, b, tau2, cov00, cov11, cov01

    def predict(self, rec: IdeaRecord) -> Prediction:
        a, b, tau2, c00, c11, c01 = self.params.get(rec.op_class, self.global_param)
        mean = a + b * rec.x_pred
        # Predictive variance = structural discrepancy tau2 + parameter uncertainty x^T Cov x + planned obs noise
        param_var = c00 + 2.0 * c01 * rec.x_pred + c11 * rec.x_pred * rec.x_pred
        total_var = tau2 + max(param_var, 0.0) + PLANNED_OBS_SE ** 2
        scale_factor = (self.df - 2.0) / self.df if self.df > 2.0 else 0.5
        t_scale = max(math.sqrt(total_var * scale_factor), 0.008)
        df = self.df
        return Prediction(mean, t_scale, df, mean, lambda g, m=mean, s=t_scale, d=df: survival_prob(m, s, g, d))


class EvidenceTierDiscrepancyModel(ForecastModel):
    """Stratifies structural discrepancy by pre-readback evidence tier rather than binary new/recombined.

    Tiers grouped cleanly into 3 physical information levels:
    - low_fidelity: paper_only, count_or_sim (no real machine timing of the candidate yet)
    - mid_fidelity: vm_or_kernel (timed on VM or isolated kernel)
    - high_fidelity: prior_i9_component, prior_i9_same_arm (components already timed on i9)
    """
    name = "evidence_tier_discrepancy"

    @staticmethod
    def _bucket(tier: str) -> str:
        if tier in ("paper_only", "count_or_sim"):
            return "low_fidelity"
        if tier == "vm_or_kernel":
            return "mid_fidelity"
        return "high_fidelity"

    def fit(self, train: list[IdeaRecord]) -> "EvidenceTierDiscrepancyModel":
        self.params: dict[str, tuple[float, float, float, float, float, float]] = {}
        self.global_param = KOHHierarchicalStudentTModel._fit_bayesian(train, 0.0, 0.75)
        priors = {"low_fidelity": 0.55, "mid_fidelity": 0.72, "high_fidelity": 0.90}
        for bkt, pb in priors.items():
            sub = [r for r in train if self._bucket(r.evidence_tier) == bkt]
            if len(sub) >= 3:
                self.params[bkt] = KOHHierarchicalStudentTModel._fit_bayesian(sub, 0.0, pb)
            else:
                self.params[bkt] = self.global_param
        return self

    def predict(self, rec: IdeaRecord) -> Prediction:
        bkt = self._bucket(rec.evidence_tier)
        a, b, tau2, c00, c11, c01 = self.params.get(bkt, self.global_param)
        mean = a + b * rec.x_pred
        param_var = c00 + 2.0 * c01 * rec.x_pred + c11 * rec.x_pred * rec.x_pred
        total_var = tau2 + max(param_var, 0.0) + PLANNED_OBS_SE ** 2
        t_scale = max(math.sqrt(total_var / 3.0), 0.008)
        return Prediction(mean, t_scale, 3.0, mean, lambda g, m=mean, s=t_scale: survival_prob(m, s, g, 3.0))


class MISOMultiSourceModel(ForecastModel):
    """Poloczek, Wang & Frazier (2017) inspired multi-information-source fusion model.

    Strictly fuses ONLY same-scale full-decode VM ratios (vm_ratio_scope == 'full_decode_vm')
    with the primary forecast source via exact bivariate correlated-source GLS (rho = 0.5),
    avoiding unit mixing with isolated single-stage kernels or redundant Callgrind copies.
    """
    name = "miso_multi_source"

    def fit(self, train: list[IdeaRecord]) -> "MISOMultiSourceModel":
        self.s1 = KOHHierarchicalStudentTModel(df=3.0).fit(train)
        vm_pairs = [
            (r.vm_x, r.y_meas)
            for r in train
            if r.vm_x is not None and r.vm_ratio_scope == "full_decode_vm"
        ]
        if len(vm_pairs) >= 4:
            # Ridge affine y = a2 + b2 * vm_x + delta_2 with posterior parameter covariance
            lam_a, lam_b = 0.002 / (0.04 ** 2), 0.002 / (0.4 ** 2)
            n = float(len(vm_pairs))
            sx = sum(v for v, _ in vm_pairs)
            sxx = sum(v * v for v, _ in vm_pairs)
            sy = sum(y for _, y in vm_pairs)
            sxy = sum(v * y for v, y in vm_pairs)
            h00, h01, h11 = n + lam_a, sx, sxx + lam_b
            a2, b2 = _solve_2x2(h00, h01, h11, sy, sxy + lam_b * 0.70)
            dof = max(len(vm_pairs) - 2, 1)
            v2 = (sum((y - (a2 + b2 * v)) ** 2 for v, y in vm_pairs) + 2.0 * (0.03 ** 2)) / (dof + 2.0)
            v2 = max(v2, 0.015 ** 2)
            det = max(h00 * h11 - h01 * h01, 1e-12)
            c00, c01, c11 = (h11 / det) * v2, (-h01 / det) * v2, (h00 / det) * v2
            self.vm_params = (a2, b2, v2, c00, c11, c01)
        else:
            self.vm_params = None
        return self

    def predict(self, rec: IdeaRecord) -> Prediction:
        p1 = self.s1.predict(rec)
        var1 = 3.0 * (p1.scale ** 2)
        mu = p1.mean_y
        var = var1
        if rec.vm_x is not None and rec.vm_ratio_scope == "full_decode_vm" and self.vm_params is not None:
            a2, b2, v2, c00, c11, c01 = self.vm_params
            mu2 = a2 + b2 * rec.vm_x
            param_var2 = max(c00 + 2.0 * c01 * rec.vm_x + c11 * rec.vm_x * rec.vm_x, 0.0)
            var2 = v2 + param_var2 + PLANNED_OBS_SE ** 2
            # Exact bivariate correlated-source GLS fusion (rho = 0.5)
            rho = 0.5
            s1, s2 = math.sqrt(var1), math.sqrt(var2)
            denom = var1 + var2 - 2.0 * rho * s1 * s2
            if denom > 1e-12:
                w1 = (var2 - rho * s1 * s2) / denom
                w1 = min(max(w1, 0.0), 1.0)
                w2 = 1.0 - w1
                mu = w1 * mu + w2 * mu2
                var = w1 * w1 * var1 + w2 * w2 * var2 + 2.0 * rho * w1 * w2 * s1 * s2
        t_scale = max(math.sqrt(var / 3.0), 0.008)
        return Prediction(mu, t_scale, 3.0, mu, lambda g, m=mu, s=t_scale: survival_prob(m, s, g, 3.0))


class OrdinalLogisticModel(ForecastModel):
    """Ho (2000) ordinal-first calibration: fits separate regularized logistic classifiers per gate,
    with monotone cumulative-minimum projection across gates to prevent quantile crossing.
    """
    name = "ordinal_logistic"

    def fit(self, train: list[IdeaRecord]) -> "OrdinalLogisticModel":
        self.train = list(train)
        self.koh = KOHHierarchicalStudentTModel(df=3.0).fit(train)
        self._gate_weights: dict[float, list[float]] = {}
        return self

    @staticmethod
    def _feats(r: IdeaRecord) -> list[float]:
        return [
            1.0,
            r.x_pred * 10.0,
            1.0 if r.op_class == "recombined" else 0.0,
            1.0 if r.evidence_tier in ("paper_only", "count_or_sim") else 0.0,
            r.stage_room_pct / 100.0,
        ]

    def _fit_gate(self, gate_y: float) -> list[float]:
        key = round(gate_y, 6)
        if key in self._gate_weights:
            return self._gate_weights[key]
        d = 5
        w = [0.0] * d
        lam = 1.5
        if not self.train:
            self._gate_weights[key] = w
            return w
        Xs = [self._feats(r) for r in self.train]
        ys = [1.0 if r.y_meas >= gate_y else 0.0 for r in self.train]
        for _ in range(12):
            grad = [0.0] * d
            H = [[0.0] * d for _ in range(d)]
            for x, y in zip(Xs, ys):
                z = max(-20.0, min(20.0, sum(wi * xi for wi, xi in zip(w, x))))
                p = 1.0 / (1.0 + math.exp(-z))
                wt = p * (1.0 - p) + 1e-6
                for i in range(d):
                    grad[i] += (y - p) * x[i]
                    for j in range(d):
                        H[i][j] += wt * x[i] * x[j]
            for i in range(d):
                pen = lam if i > 0 else 0.25
                grad[i] -= pen * w[i]
                H[i][i] += pen
            step = _solve_linear(H, grad)
            w = [wi + si for wi, si in zip(w, step)]
        self._gate_weights[key] = w
        return w

    def _raw_prob(self, feats: list[float], g: float) -> float:
        w = self._fit_gate(g)
        z = max(-20.0, min(20.0, sum(wi * xi for wi, xi in zip(w, feats))))
        return 1.0 / (1.0 + math.exp(-z))

    def predict(self, rec: IdeaRecord) -> Prediction:
        base = self.koh.predict(rec)
        feats = self._feats(rec)
        # Enforce non-increasing survival across standard gates [0%, 1%, 2%, 3%] via monotone projection
        std_gates = [0.0, -math.log(0.99), -math.log(0.98), -math.log(0.97)]
        raw_ps = [self._raw_prob(feats, g) for g in std_gates]
        # Rearrangement / isotonic non-increasing average of adjacent violators (PAV on 4 points)
        blocks: list[list[float]] = [[p] for p in raw_ps]
        i = 0
        while i < len(blocks) - 1:
            m1 = sum(blocks[i]) / len(blocks[i])
            m2 = sum(blocks[i + 1]) / len(blocks[i + 1])
            if m1 < m2:
                blocks[i] = blocks[i] + blocks[i + 1]
                blocks.pop(i + 1)
                if i > 0:
                    i -= 1
            else:
                i += 1
        mono_ps = [sum(b) / len(b) for b in blocks for _ in b]
        gate_map = {round(g, 6): p for g, p in zip(std_gates, mono_ps)}

        def pfn(g: float) -> float:
            k = round(g, 6)
            if k in gate_map:
                return gate_map[k]
            return self._raw_prob(feats, g)

        rscore = pfn(-math.log(0.99)) + 0.5 * pfn(-math.log(0.97))
        return Prediction(base.mean_y, base.scale, base.df, rscore, pfn)


class RegimeMixtureDiscrepancyModel(ForecastModel):
    """Two-component discrete regime mixture: separates sign-flip failure probability
    from conditional positive-regime realization slope.

    Directly tests whether explicitly modeling discrete structural failures
    (cache spills, page-fault stalls, layout regressions) improves sign (0%) and
    gate calibration over unimodal shrinkage.
    """
    name = "regime_mixture"

    def fit(self, train: list[IdeaRecord]) -> "RegimeMixtureDiscrepancyModel":
        self.cls_params: dict[str, tuple[float, float, float, float, float]] = {}
        self.global_params = self._fit_sub(train, prior_b=0.80)
        for cls, pb in (("new", 0.72), ("recombined", 0.90)):
            sub = [r for r in train if r.op_class == cls]
            self.cls_params[cls] = self._fit_sub(sub, prior_b=pb) if len(sub) >= 4 else self.global_params
        return self

    @staticmethod
    def _fit_sub(sub: list[IdeaRecord], prior_b: float) -> tuple[float, float, float, float, float]:
        if not sub:
            return 0.25, prior_b, 0.03, -0.02, 0.025
        negs = [r for r in sub if r.y_meas < 0.0]
        poss = [r for r in sub if r.y_meas >= 0.0]
        # Beta(1, 3) smoothed sign-flip probability
        p_flip = (len(negs) + 1.0) / (len(sub) + 4.0)
        # Positive-regime ridge slope through origin
        lam = 0.002 / (0.35 ** 2)
        den = sum(r.x_pred ** 2 for r in poss) + lam
        num = sum(r.x_pred * r.y_meas for r in poss) + lam * prior_b
        b_pos = num / den
        if poss:
            sd_pos = math.sqrt((sum((r.y_meas - b_pos * r.x_pred) ** 2 for r in poss) + 2.0 * (0.025 ** 2)) / (len(poss) + 2.0))
        else:
            sd_pos = 0.03
        if negs:
            mu_neg = sum(r.y_meas for r in negs) / len(negs)
            sd_neg = math.sqrt((sum((r.y_meas - mu_neg) ** 2 for r in negs) + (0.02 ** 2)) / (len(negs) + 1.0))
        else:
            mu_neg, sd_neg = -0.02, 0.025
        return p_flip, b_pos, max(sd_pos, 0.015), mu_neg, max(sd_neg, 0.015)

    def predict(self, rec: IdeaRecord) -> Prediction:
        p_flip, b_pos, sd_pos, mu_neg, sd_neg = self.cls_params.get(rec.op_class, self.global_params)
        mu_pos = b_pos * rec.x_pred
        mean = (1.0 - p_flip) * mu_pos + p_flip * mu_neg
        # Mixture variance
        var = (1.0 - p_flip) * (sd_pos ** 2 + (mu_pos - mean) ** 2) + p_flip * (sd_neg ** 2 + (mu_neg - mean) ** 2)
        sd = max(math.sqrt(var), 0.012)

        def pfn(g: float) -> float:
            p_pos = survival_prob(mu_pos, sd_pos, g, None)
            p_neg = survival_prob(mu_neg, sd_neg, g, None)
            return (1.0 - p_flip) * p_pos + p_flip * p_neg

        return Prediction(mean, sd, None, mean, pfn)


def all_models() -> list[ForecastModel]:
    return [
        RawForecastModel(),
        ZeroNullModel(),
        ClassBaseRateModel(),
        StageHeadroomModel(),
        FixedShrink040092Model(),
        ShrinkOriginOLSModel(),
        AffineDiscrepancyModel(),
        KOHHierarchicalStudentTModel(df=3.0),
        EvidenceTierDiscrepancyModel(),
        MISOMultiSourceModel(),
        OrdinalLogisticModel(),
        RegimeMixtureDiscrepancyModel(),
    ]
