//! App state: instances, views, ring buffers (sparkline history), snapshot
//! extraction from raw Basalt JSON.

use serde_json::Value;

/// Sparkline history depth (samples).
pub const RING_CAP: usize = 120;

/// r6: fixed cap on retained requests — bounds RAM no matter how much
/// history the endpoint serves; the requests table scrolls against this
/// capped buffer.
pub const MAX_RETAINED_REQUESTS: usize = 500;

/// r6: rows scrolled per PageUp/PageDown in the requests table.
pub const REQ_PAGE: usize = 10;

/// r13: lines scrolled per PageUp/PageDown in the logs stream (same
/// page size as the requests table).
pub const LOG_PAGE: usize = 10;

/// Fixed-capacity FIFO ring buffer: `push` evicts the oldest when full.
#[derive(Debug, Clone)]
pub struct Ring<T> {
    buf: Vec<T>,
    cap: usize,
}

impl<T: Clone> Default for Ring<T> {
    fn default() -> Self {
        Self::new(RING_CAP)
    }
}

impl<T: Clone> Ring<T> {
    pub fn new(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap.max(1)),
            cap: cap.max(1),
        }
    }

    pub fn push(&mut self, v: T) {
        if self.buf.len() == self.cap {
            self.buf.remove(0);
        }
        self.buf.push(v);
    }

    /// Chronological order (oldest first).
    pub fn iter(&self) -> std::slice::Iter<'_, T> {
        self.buf.iter()
    }

    pub fn values(&self) -> Vec<T> {
        self.buf.clone()
    }

    pub fn last(&self) -> Option<&T> {
        self.buf.last()
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }

    pub fn clear(&mut self) {
        self.buf.clear();
    }
}

/// Dashboard views (mirror the web dashboard tabs). The four drill-down
/// tabs; the always-on overview is the pinned hero strip, not a tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Requests,
    Slots,
    Hardware,
    Logs,
}

impl View {
    pub const ALL: [View; 4] = [View::Requests, View::Slots, View::Hardware, View::Logs];

    pub fn label(self) -> &'static str {
        match self {
            View::Requests => "Requests",
            View::Slots => "Slots",
            View::Hardware => "Hardware",
            View::Logs => "Logs",
        }
    }

    /// Position of the view in [`View::ALL`] (tab order).
    pub fn index(self) -> usize {
        View::ALL.iter().position(|v| *v == self).unwrap_or(0)
    }

    /// Next tab, wrapping around.
    pub fn next(self) -> View {
        View::ALL[(self.index() + 1) % View::ALL.len()]
    }

    /// Previous tab, wrapping around.
    pub fn prev(self) -> View {
        View::ALL[(self.index() + View::ALL.len() - 1) % View::ALL.len()]
    }
}

/// Map a digit key (`'1'..='4'`) to its tab view; other chars are not
/// tab keys. Single source of truth for the `1`–`4` bindings.
pub fn view_for_digit(c: char) -> Option<View> {
    match c {
        '1' => Some(View::Requests),
        '2' => Some(View::Slots),
        '3' => Some(View::Hardware),
        '4' => Some(View::Logs),
        _ => None,
    }
}

/// Connection state per instance (header state dot).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnState {
    Live,
    Offline,
    Unauthorized,
    Unknown,
}

impl ConnState {
    pub fn label(self) -> &'static str {
        match self {
            ConnState::Live => "LIVE",
            ConnState::Offline => "OFFLINE",
            ConnState::Unauthorized => "UNAUTH",
            ConnState::Unknown => "...",
        }
    }
}

/// Logs view filter: `a` all / `w` warnings-only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFilter {
    All,
    Warnings,
}

/// Expert-lookup split: where experts were served from.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ExpertsInfo {
    pub vram: Option<f64>,
    pub pcie: Option<f64>,
    pub ram: Option<f64>,
}

/// v2.1 expert map sampled from `/metrics`: one entry per sampled expert,
/// indices aligned across the three arrays.
#[derive(Debug, Clone, Default)]
pub struct ExpertsMap {
    pub total: u64,
    pub window_s: f64,
    pub tier: Vec<i64>,
    pub routed: Vec<f64>,
    pub recent: Vec<f64>,
}

#[derive(Debug, Clone)]
pub struct GpuInfo {
    pub index: i64,
    /// r11: model name + architecture from `/metrics` `hardware_static`
    /// (head + sub-line of the GPU panel); `fan` from the dynamic
    /// hardware row when the engine reports one (placeholder otherwise).
    pub name: Option<String>,
    pub arch: Option<String>,
    pub fan: Option<f64>,
    pub util: Option<f64>,
    pub temp: Option<f64>,
    pub power: Option<f64>,
    pub power_limit: Option<f64>,
    pub mem_used: Option<f64>,
    pub mem_total: Option<f64>,
    pub pcie_rx_mb: Option<f64>,
    pub pcie_tx_mb: Option<f64>,
    pub sm_clock: Option<i64>,
    pub mem_clock: Option<i64>,
    pub throttle: String,
}

#[derive(Debug, Clone)]
pub struct RequestInfo {
    pub id: String,
    pub path: String,
    pub slot: Option<i64>,
    pub time: f64,
    pub duration_s: Option<f64>,
    pub output_tokens: Option<i64>,
    pub decode_tok_s: Option<f64>,
    /// v8: prompt size + cached/reused prefix size, K-notation in the table.
    pub prompt_tokens: Option<i64>,
    pub reused: Option<i64>,
    /// v8: time-to-first-token in seconds (`0.34s` format).
    pub ttft_s: Option<f64>,
    /// v8: cache hit ratio 0..=1 (`89%` format).
    pub hit_rate: Option<f64>,
    /// v8: parsed and stored, but not displayed yet (reserved).
    pub finish: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TotalsInfo {
    pub requests: u64,
    pub prompt: u64,
    pub written: u64,
    pub since: u64,
}

/// One configured instance plus everything we learned about it.
#[derive(Debug)]
pub struct Instance {
    pub name: String,
    pub url: String,
    pub conn: ConnState,
    pub detail: Option<String>,
    pub loaded: Option<bool>,
    pub model: Option<String>,
    pub live_state: Option<String>,
    pub decode_tps: Option<f64>,
    pub prefill_tps: Option<f64>,
    pub experts: Option<ExpertsInfo>,
    pub experts_map: Option<ExpertsMap>,
    pub gpus: Vec<GpuInfo>,
    pub cpu_util: Option<f64>,
    pub ram_used: Option<f64>,
    pub ram_total: Option<f64>,
    /// r11: host statics from `/metrics` `hardware_static` — CPU model,
    /// core/thread counts, driver + CUDA versions, RAM type (when the
    /// engine reports one). Rendered into the Hardware-tab heads/subs.
    pub cpu_name: Option<String>,
    pub cores: Option<i64>,
    pub threads: Option<i64>,
    pub driver: Option<String>,
    pub cuda: Option<String>,
    pub ram_type: Option<String>,
    /// r11: dynamic CPU detail — per-CCD UTILIZATION (r14: not
    /// temperatures; the CPU-panel temp stat renders `cpu_temp` from the
    /// host hwmon instead), plus defensive power/clock keys the engine
    /// may start reporting (placeholder until then).
    pub cpu_ccd: Vec<f64>,
    pub cpu_power: Option<f64>,
    pub cpu_clock_ghz: Option<f64>,
    /// r14: CPU package temperature (°C) — the engine reports no CPU
    /// temp field, so this falls back to the host hwmon (k10temp /
    /// coretemp); `None` when no CPU sensor resolves (the Temp stat
    /// then drops, per the no-`n/a` policy).
    pub cpu_temp: Option<f64>,
    /// r11: swap meter inputs (top-level `/metrics` `swap` object; the
    /// row renders with `n/a` placeholders while the engine reports
    /// none).
    pub swap_used: Option<f64>,
    pub swap_total: Option<f64>,
    /// r11: Memory-panel stat inputs — RAM-resident experts bytes and
    /// engine RSS bytes (placeholder until reported).
    pub ram_experts_bytes: Option<f64>,
    pub engine_rss_bytes: Option<f64>,
    /// r11: experts head-sub inputs — resident/total expert counts from
    /// the engine counters (`expert_slots` / `expert_total`).
    pub expert_resident: Option<i64>,
    pub expert_total: Option<i64>,
    /// r11: last successful `/metrics` apply — feeds the experts
    /// head-sub "looked up <age>" recency.
    pub metrics_at: Option<std::time::Instant>,
    /// Retained requests, newest first — accumulated across polls
    /// (deduped by id), capped at MAX_RETAINED_REQUESTS.
    pub requests: Vec<RequestInfo>,
    pub totals: Option<TotalsInfo>,
    /// Raw `/slots` body (array).
    pub slots: Option<Value>,
    /// Raw `/api/logs` body (object with `lines`).
    pub logs: Option<Value>,
}

impl Instance {
    pub fn new(name: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            url: url.into(),
            conn: ConnState::Unknown,
            detail: None,
            loaded: None,
            model: None,
            live_state: None,
            decode_tps: None,
            prefill_tps: None,
            experts: None,
            experts_map: None,
            gpus: Vec::new(),
            cpu_util: None,
            ram_used: None,
            ram_total: None,
            cpu_name: None,
            cores: None,
            threads: None,
            driver: None,
            cuda: None,
            ram_type: None,
            cpu_ccd: Vec::new(),
            cpu_temp: None,
            cpu_power: None,
            cpu_clock_ghz: None,
            swap_used: None,
            swap_total: None,
            ram_experts_bytes: None,
            engine_rss_bytes: None,
            expert_resident: None,
            expert_total: None,
            metrics_at: None,
            requests: Vec::new(),
            totals: None,
            slots: None,
            logs: None,
        }
    }
}

/// Sparkline history rings, fed from each accepted metrics snapshot.
#[derive(Debug, Default)]
pub struct Rings {
    pub decode: Ring<f64>,
    pub prefill: Ring<f64>,
    pub gpu_temp: Ring<f64>,
    pub gpu_power: Ring<f64>,
    pub gpu_util: Ring<f64>,
    /// v7: VRAM utilization history (percent), feeds the VRAM merged-row sparkline.
    pub vram_util: Ring<f64>,
    pub cpu_util: Ring<f64>,
    /// v3: RAM utilization history (percent), feeds the RAM history graph.
    pub ram_util: Ring<f64>,
}

impl Rings {
    pub fn new() -> Self {
        Self::default()
    }

    /// Push one sample per available metric (skips `None` values).
    pub fn push_metrics(&mut self, m: &Instance) {
        if let Some(x) = m.decode_tps {
            self.decode.push(x);
        }
        if let Some(x) = m.prefill_tps {
            self.prefill.push(x);
        }
        if let Some(g) = m.gpus.first() {
            if let Some(x) = g.temp {
                self.gpu_temp.push(x);
            }
            if let Some(x) = g.power {
                self.gpu_power.push(x);
            }
            if let Some(x) = g.util {
                self.gpu_util.push(x);
            }
            // v7: VRAM utilization sample for the merged-row sparkline.
            if let (Some(u), Some(tt)) = (g.mem_used, g.mem_total)
                && tt > 0.0
            {
                self.vram_util.push(u / tt * 100.0);
            }
        }
        if let Some(x) = m.cpu_util {
            self.cpu_util.push(x);
        }
        if let (Some(u), Some(tt)) = (m.ram_used, m.ram_total)
            && tt > 0.0
        {
            self.ram_util.push(u / tt * 100.0);
        }
    }
}

/// Full application state.
pub struct App {
    pub instances: Vec<Instance>,
    pub active: usize,
    pub view: View,
    pub frozen: bool,
    pub theme_idx: usize,
    /// v3: experts-map glyph style (config `map_glyphs`).
    pub map_glyphs: crate::ui::widgets::MapGlyphs,
    pub rings: Rings,
    pub status: Option<String>,
    pub help: bool,
    /// r6: requests-table scroll window — index of the first visible row
    /// into the filtered request list (clamped to the viewport at draw).
    pub req_scroll: usize,
    /// r13: logs-stream scroll window — index of the first visible line
    /// into the filtered log buffer (clamped to the viewport at draw);
    /// mirrors the r6 requests-table scroll pattern.
    pub log_scroll: usize,
    /// Request filter text (edited with `/`).
    pub filter: String,
    /// True while the filter input is being edited.
    pub filtering: bool,
    pub log_filter: LogFilter,
    /// Set whenever the screen should be redrawn.
    pub dirty: bool,
}

impl App {
    pub fn new(instances: Vec<Instance>) -> Self {
        Self {
            instances,
            active: 0,
            view: View::Requests,
            frozen: false,
            theme_idx: 0,
            map_glyphs: Default::default(),
            rings: Rings::new(),
            status: None,
            help: false,
            req_scroll: 0,
            log_scroll: 0,
            filter: String::new(),
            filtering: false,
            log_filter: LogFilter::All,
            dirty: true,
        }
    }

    pub fn active_instance(&self) -> &Instance {
        &self.instances[self.active.min(self.instances.len() - 1)]
    }

    pub fn active_instance_mut(&mut self) -> &mut Instance {
        let i = self.active.min(self.instances.len() - 1);
        &mut self.instances[i]
    }

    /// Tab / Shift-Tab instance switching (wraps around).
    pub fn cycle_instance(&mut self, dir: i32) {
        if self.instances.len() <= 1 {
            return;
        }
        let n = self.instances.len() as i32;
        let idx = (self.active as i32 + dir).rem_euclid(n) as usize;
        self.active = idx;
        self.status = None;
        self.dirty = true;
    }

    pub fn next_theme(&mut self) {
        self.theme_idx = (self.theme_idx + 1) % crate::ui::THEME_COUNT;
        self.dirty = true;
    }

    // ---- snapshot application ----

    pub fn apply_metrics(&mut self, idx: usize, v: &Value) {
        let Some(inst) = self.instances.get_mut(idx) else {
            return;
        };
        inst.conn = ConnState::Live;
        inst.detail = None;
        if let Some(m) = v
            .get("engine")
            .and_then(|e| e.get("model"))
            .and_then(|m| m.as_str())
        {
            inst.model = Some(m.to_string());
        }
        if let Some(s) = v
            .get("live")
            .and_then(|l| l.get("state"))
            .and_then(|s| s.as_str())
        {
            inst.live_state = Some(s.to_string());
        }
        inst.decode_tps = extract_decode(v);
        inst.prefill_tps = extract_prefill(v);
        inst.gpus = extract_gpus(v);
        inst.cpu_util = v
            .get("hardware")
            .and_then(|h| h.get("cpu"))
            .and_then(|c| c.as_f64());
        inst.ram_used = v
            .get("hardware")
            .and_then(|h| h.get("ram_used"))
            .and_then(|c| c.as_f64());
        inst.ram_total = v
            .get("hardware")
            .and_then(|h| h.get("ram_total"))
            .and_then(|c| c.as_f64());
        // r11: host statics — CPU model/cores/threads, driver + CUDA,
        // RAM type (defensive: absent keys stay `None` and render as
        // placeholders).
        if let Some(s) = v.get("hardware_static") {
            inst.cpu_name = s
                .get("cpu_name")
                .and_then(|x| x.as_str())
                .map(str::to_string);
            inst.cores = s.get("cores").and_then(|x| x.as_i64());
            inst.threads = s.get("threads").and_then(|x| x.as_i64());
            inst.driver = s.get("driver").and_then(|x| x.as_str()).map(str::to_string);
            inst.cuda = s.get("cuda").and_then(|x| x.as_str()).map(str::to_string);
            inst.ram_type = s
                .get("ram_type")
                .and_then(|x| x.as_str())
                .map(str::to_string);
        }
        // r11: dynamic CPU detail (per-CCD utilization + defensive
        // power/clock); r14: cpu_temp from the engine field when present,
        // else the host hwmon fallback.
        if let Some(h) = v.get("hardware") {
            inst.cpu_ccd = h
                .get("cpu_ccd")
                .and_then(|x| x.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
                .unwrap_or_default();
            inst.cpu_power = h.get("cpu_power").and_then(|x| x.as_f64());
            inst.cpu_clock_ghz = h.get("cpu_clock_ghz").and_then(|x| x.as_f64());
            inst.cpu_temp = h
                .get("cpu_temp")
                .and_then(|x| x.as_f64())
                .or_else(host_cpu_temp);
            inst.ram_experts_bytes = h
                .get("ram_parts")
                .and_then(|p| p.get("experts"))
                .and_then(|x| x.as_f64());
            inst.engine_rss_bytes = h
                .get("engine_rss")
                .or_else(|| h.get("engine_rss_bytes"))
                .or_else(|| h.get("rss_bytes"))
                .and_then(|x| x.as_f64());
        }
        // r11: swap meter inputs — top-level `swap` object when the
        // engine reports one. r13: when the engine reports `swap: null`
        // (or omits it), fall back to host /proc/meminfo (the TUI runs
        // on the engine host) so the swap meter renders real numbers;
        // placeholder discipline keeps the row when neither resolves.
        if let Some(s) = v.get("swap").and_then(|s| s.as_object()) {
            inst.swap_used = s.get("used").and_then(|x| x.as_f64());
            inst.swap_total = s.get("total").and_then(|x| x.as_f64());
        }
        if inst.swap_total.is_none()
            && let Some((used, total)) = host_swap()
        {
            inst.swap_used = Some(used);
            inst.swap_total = Some(total);
        }
        // r7: accumulate across polls — `/metrics` serves only the most
        // recent ~12 requests per poll, so merge each poll into the
        // retained buffer (dedupe by id, newest first) instead of
        // replacing it, then cap at MAX_RETAINED_REQUESTS so RAM stays
        // bounded (`extract_requests` serves newest first).
        let fresh = extract_requests(v);
        let mut merged: Vec<RequestInfo> = Vec::with_capacity(fresh.len() + inst.requests.len());
        let mut seen: std::collections::HashSet<String> =
            std::collections::HashSet::with_capacity(fresh.len() + inst.requests.len());
        // Fresh poll entries first (newest), then the retained history;
        // duplicates keep only their first (newest) copy.
        for r in fresh.into_iter().chain(inst.requests.drain(..)) {
            if seen.insert(r.id.clone()) {
                merged.push(r);
            }
        }
        inst.requests = merged;
        inst.requests.truncate(MAX_RETAINED_REQUESTS);
        inst.experts_map = v.get("experts_map").map(|m| ExpertsMap {
            total: m.get("total").and_then(|x| x.as_u64()).unwrap_or(0),
            window_s: m.get("window_s").and_then(|x| x.as_f64()).unwrap_or(0.0),
            tier: m
                .get("tier")
                .and_then(|x| x.as_array())
                .map(|a| {
                    a.iter()
                        .map(|x| {
                            x.as_i64()
                                .or_else(|| x.as_f64().map(|f| f as i64))
                                .unwrap_or(0)
                        })
                        .collect()
                })
                .unwrap_or_default(),
            routed: m
                .get("routed")
                .and_then(|x| x.as_array())
                .map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect())
                .unwrap_or_default(),
            recent: m
                .get("recent")
                .and_then(|x| x.as_array())
                .map(|a| a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect())
                .unwrap_or_default(),
        });
        inst.totals = v.get("totals").map(|t| TotalsInfo {
            requests: t.get("requests").and_then(|x| x.as_u64()).unwrap_or(0),
            prompt: t.get("prompt").and_then(|x| x.as_u64()).unwrap_or(0),
            written: t.get("written").and_then(|x| x.as_u64()).unwrap_or(0),
            since: t.get("since").and_then(|x| x.as_u64()).unwrap_or(0),
        });
        // Fallback experts split from engine counters (slots refine it later).
        let total = v
            .get("engine")
            .and_then(|e| e.get("expert_total"))
            .and_then(|x| x.as_f64())
            .filter(|x| *x > 0.0);
        let resident = v
            .get("engine")
            .and_then(|e| e.get("expert_slots"))
            .and_then(|x| x.as_f64());
        if let (Some(total), Some(resident)) = (total, resident) {
            inst.experts = Some(ExpertsInfo {
                vram: Some((resident / total).clamp(0.0, 1.0)),
                pcie: None,
                ram: None,
            });
        }
        // r11: experts head-sub counts (resident/total) straight from the
        // engine counters — independent of the slot-derived split above.
        inst.expert_resident = v
            .get("engine")
            .and_then(|e| e.get("expert_slots"))
            .and_then(|x| x.as_i64());
        inst.expert_total = v
            .get("engine")
            .and_then(|e| e.get("expert_total"))
            .and_then(|x| x.as_i64());
        // r11: recency stamp for the experts head-sub "looked up <age>".
        inst.metrics_at = Some(std::time::Instant::now());
        self.rings.push_metrics(inst);
        self.retire_transient_status(idx);
    }

    pub fn apply_slots(&mut self, idx: usize, v: &Value) {
        let Some(inst) = self.instances.get_mut(idx) else {
            return;
        };
        inst.conn = ConnState::Live;
        inst.slots = Some(v.clone());
        // Expert-lookup split: average per-slot hit shares (peer = PCIe,
        // cpu = RAM) across slots that report hit data.
        if let Some(arr) = v.as_array() {
            let mut n = 0usize;
            let (mut vram, mut peer, mut cpu) = (0.0f64, 0.0f64, 0.0f64);
            for slot in arr {
                if let Some(hit) = slot.get("hit")
                    && let Some(x) = hit.get("vram").and_then(|x| x.as_f64())
                {
                    vram += x;
                    peer += hit.get("peer").and_then(|x| x.as_f64()).unwrap_or(0.0);
                    cpu += hit.get("cpu").and_then(|x| x.as_f64()).unwrap_or(0.0);
                    n += 1;
                }
            }
            if n > 0 {
                inst.experts = Some(ExpertsInfo {
                    vram: Some(vram / n as f64),
                    pcie: Some(peer / n as f64),
                    ram: Some(cpu / n as f64),
                });
            }
        }
        self.retire_transient_status(idx);
    }

    pub fn apply_logs(&mut self, idx: usize, v: &Value) {
        let Some(inst) = self.instances.get_mut(idx) else {
            return;
        };
        inst.conn = ConnState::Live;
        inst.logs = Some(v.clone());
        self.retire_transient_status(idx);
    }

    pub fn apply_health(&mut self, idx: usize, v: &Value) {
        let Some(inst) = self.instances.get_mut(idx) else {
            return;
        };
        inst.conn = ConnState::Live;
        inst.detail = None;
        inst.loaded = v.get("loaded").and_then(|x| x.as_bool());
        self.retire_transient_status(idx);
    }

    /// v7.1: retire transient status labels ("Refreshing...", "Evicting
    /// conversation cache...", "Opened <url> in browser") once a successful
    /// poll for the active instance lands. Error statuses retire on the next
    /// success too. Refresh/keymap/rendering behaviour is unchanged.
    fn retire_transient_status(&mut self, idx: usize) {
        if idx == self.active {
            self.status = None;
            self.dirty = true;
        }
    }

    pub fn mark_failed(&mut self, idx: usize, err: &str) {
        let Some(inst) = self.instances.get_mut(idx) else {
            return;
        };
        inst.conn = if err.contains("bad json") {
            // Malformed body: skip snapshot, keep last data, note it.
            ConnState::Live
        } else {
            match classify_err(err) {
                ErrKind::Unauthorized => ConnState::Unauthorized,
                ErrKind::Other => ConnState::Offline,
            }
        };
        inst.detail = Some(err.to_string());
        self.dirty = true;
    }

    pub fn action_done(&mut self, idx: usize, msg: &str, ok: bool) {
        let Some(inst) = self.instances.get_mut(idx) else {
            return;
        };
        inst.detail = if ok { None } else { Some(msg.to_string()) };
        if ok {
            self.status = Some(msg.to_string());
        }
        self.dirty = true;
    }

    /// Requests passing the active text filter (newest first).
    pub fn filtered_requests(&self) -> Vec<&RequestInfo> {
        let q = self.filter.trim().to_lowercase();
        self.active_instance()
            .requests
            .iter()
            .filter(|r| {
                q.is_empty()
                    || r.id.to_lowercase().contains(&q)
                    || r.path.to_lowercase().contains(&q)
                    || r.slot
                        .map(|s| format!("s{s}"))
                        .unwrap_or_default()
                        .contains(&q)
            })
            .collect()
    }

    /// r6: scroll the requests table window by `delta` rows (negative =
    /// toward newer/top). Clamped to the filtered buffer length so the
    /// offset always names a real row; the renderer further clamps to the
    /// visible viewport when it draws.
    pub fn scroll_requests(&mut self, delta: isize) {
        let len = self.filtered_requests().len();
        let max = len.saturating_sub(1);
        let next = (self.req_scroll as isize + delta).clamp(0, max as isize);
        self.req_scroll = next as usize;
        self.dirty = true;
    }

    /// r6: jump the requests window to the top (newest) row.
    pub fn scroll_requests_top(&mut self) {
        self.req_scroll = 0;
        self.dirty = true;
    }

    /// r6: jump the requests window to the bottom (oldest) row.
    pub fn scroll_requests_bottom(&mut self) {
        let len = self.filtered_requests().len();
        self.req_scroll = len.saturating_sub(1);
        self.dirty = true;
    }

    /// r13: scroll the logs-stream window by `delta` lines (negative =
    /// toward older/top; the stream keeps newest-last). Clamped to the
    /// filtered buffer length so the offset always names a real line;
    /// the renderer further clamps to the visible viewport when it draws.
    pub fn scroll_logs(&mut self, delta: isize) {
        let len = self.filtered_log_lines().len();
        let max = len.saturating_sub(1);
        let next = (self.log_scroll as isize + delta).clamp(0, max as isize);
        self.log_scroll = next as usize;
        self.dirty = true;
    }

    /// r13: jump the logs stream to the top (oldest) line.
    pub fn scroll_logs_top(&mut self) {
        self.log_scroll = 0;
        self.dirty = true;
    }

    /// r13: jump the logs stream to the bottom (newest) line.
    pub fn scroll_logs_bottom(&mut self) {
        let len = self.filtered_log_lines().len();
        self.log_scroll = len.saturating_sub(1);
        self.dirty = true;
    }

    /// Log lines passing the active filter.
    pub fn filtered_log_lines(&self) -> Vec<&serde_json::Map<String, Value>> {
        let Some(logs) = &self.active_instance().logs else {
            return Vec::new();
        };
        let Some(lines) = logs.get("lines").and_then(|l| l.as_array()) else {
            return Vec::new();
        };
        lines
            .iter()
            .filter_map(|l| l.as_object())
            .filter(|l| match self.log_filter {
                LogFilter::All => true,
                LogFilter::Warnings => {
                    matches!(
                        l.get("lvl").and_then(|x| x.as_str()),
                        Some("warn") | Some("warning") | Some("error")
                    )
                }
            })
            .collect()
    }
}

/// Messages flowing from poller / action tasks into the event loop.
pub enum PollMsg {
    /// Full `/metrics` body for instance `idx`.
    Metrics(usize, serde_json::Value),
    /// `/slots` body for instance `idx`.
    Slots(usize, serde_json::Value),
    /// `/api/logs` body for instance `idx`.
    Logs(usize, serde_json::Value),
    /// `/health` body for idle instance `idx`.
    Health(usize, serde_json::Value),
    /// Poll failure for instance `idx` (message text).
    Failed(usize, String),
    /// Action finished: instance, status text, success.
    ActionDone(usize, String, bool),
}

/// How a poll failure should be classified.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrKind {
    Unauthorized,
    Other,
}

pub fn classify_err(err: &str) -> ErrKind {
    if err.contains("unauthorized") || err.contains("401") || err.contains("403") {
        ErrKind::Unauthorized
    } else {
        ErrKind::Other
    }
}

fn extract_decode(v: &Value) -> Option<f64> {
    if let Some(x) = v
        .get("live")
        .and_then(|l| l.get("tok_s"))
        .and_then(|x| x.as_f64())
    {
        return Some(x);
    }
    v.get("requests")
        .and_then(|r| r.as_array())
        .and_then(|a| a.first())
        .and_then(|r| r.get("decode_tok_s"))
        .and_then(|x| x.as_f64())
}

fn extract_prefill(v: &Value) -> Option<f64> {
    if let Some(x) = v
        .get("live")
        .and_then(|l| l.get("prefill_tok_s_mean"))
        .and_then(|x| x.as_f64())
    {
        return Some(x);
    }
    let r = v.get("requests")?.as_array()?.first()?;
    let prompt = r.get("prompt_tokens").and_then(|x| x.as_f64())?;
    let ms = r
        .get("prompt_ms")
        .and_then(|x| x.as_f64())
        .filter(|x| *x > 0.0)?;
    Some(prompt / (ms / 1000.0))
}

fn extract_gpus(v: &Value) -> Vec<GpuInfo> {
    v.get("hardware")
        .and_then(|h| h.get("gpus"))
        .and_then(|g| g.as_array())
        .map(|arr| {
            // r11: statics (model name, architecture) ride a parallel
            // `hardware_static.gpus` array, aligned by index; missing
            // entries leave the head/sub slots on placeholders.
            let statics = v
                .get("hardware_static")
                .and_then(|h| h.get("gpus"))
                .and_then(|g| g.as_array());
            arr.iter()
                .enumerate()
                .map(|(pos, g)| {
                    let index = g.get("index").and_then(|x| x.as_i64()).unwrap_or(0);
                    let stat = |key: &str| {
                        statics.and_then(|s| {
                            s.iter()
                                .find(|e| {
                                    e.get("index")
                                        .and_then(|x| x.as_i64())
                                        .is_none_or(|i| i == index)
                                })
                                .or_else(|| s.get(pos))
                                .and_then(|e| e.get(key))
                                .and_then(|x| x.as_str())
                                .map(str::to_string)
                        })
                    };
                    GpuInfo {
                        index,
                        name: stat("name"),
                        arch: stat("arch"),
                        fan: g.get("fan").and_then(|x| x.as_f64()),
                        util: g.get("util").and_then(|x| x.as_f64()),
                        temp: g.get("temp").and_then(|x| x.as_f64()),
                        power: g.get("power").and_then(|x| x.as_f64()),
                        power_limit: g.get("power_limit").and_then(|x| x.as_f64()),
                        mem_used: g.get("mem_used").and_then(|x| x.as_f64()),
                        mem_total: g.get("mem_total").and_then(|x| x.as_f64()),
                        pcie_rx_mb: g.get("pcie_rx_mb").and_then(|x| x.as_f64()),
                        pcie_tx_mb: g.get("pcie_tx_mb").and_then(|x| x.as_f64()),
                        sm_clock: g.get("sm_clock").and_then(|x| x.as_i64()),
                        mem_clock: g.get("mem_clock").and_then(|x| x.as_i64()),
                        throttle: g
                            .get("throttle")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn extract_requests(v: &Value) -> Vec<RequestInfo> {
    v.get("requests")
        .and_then(|r| r.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|r| {
                    Some(RequestInfo {
                        id: r.get("id").and_then(|x| x.as_str())?.to_string(),
                        path: r
                            .get("path")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                        slot: r.get("slot").and_then(|x| x.as_i64()),
                        time: r.get("time").and_then(|x| x.as_f64()).unwrap_or(0.0),
                        duration_s: r.get("duration_s").and_then(|x| x.as_f64()),
                        output_tokens: r.get("output_tokens").and_then(|x| x.as_i64()),
                        decode_tok_s: r.get("decode_tok_s").and_then(|x| x.as_f64()),
                        prompt_tokens: r.get("prompt_tokens").and_then(|x| x.as_i64()),
                        reused: r.get("reused").and_then(|x| x.as_i64()),
                        ttft_s: r.get("ttft_s").and_then(|x| x.as_f64()),
                        hit_rate: r.get("hit_rate").and_then(|x| x.as_f64()),
                        finish: r.get("finish").and_then(|x| x.as_str()).map(str::to_string),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// r13: parse SwapTotal/SwapFree (kB values) out of /proc/meminfo text
/// into `(used, total)` bytes — the host-swap fallback for the engine's
/// null `swap` field. Returns `None` when either value is missing or no
/// swap is configured (total <= 0), so callers keep placeholder
/// discipline.
pub fn parse_meminfo_swap(text: &str) -> Option<(f64, f64)> {
    let mut total: Option<f64> = None;
    let mut free: Option<f64> = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("SwapTotal:") {
            total = rest
                .split_whitespace()
                .next()
                .and_then(|x| x.parse::<f64>().ok());
        } else if let Some(rest) = line.strip_prefix("SwapFree:") {
            free = rest
                .split_whitespace()
                .next()
                .and_then(|x| x.parse::<f64>().ok());
        }
    }
    let (t, f) = (total?, free?);
    if !t.is_finite() || t <= 0.0 {
        return None;
    }
    Some(((t - f) * 1024.0, t * 1024.0))
}

/// r13: host swap `(used, total)` in bytes from /proc/meminfo — `None`
/// when the file is unreadable or no swap is configured.
pub fn host_swap() -> Option<(f64, f64)> {
    parse_meminfo_swap(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

/// r14: CPU package temperature from the host hwmon — the engine reports
/// no CPU temp field, so scan /sys/class/hwmon and prefer the AMD
/// (k10temp) / Intel (coretemp) package sensors; millidegrees -> °C.
/// `None` when no CPU sensor resolves (the Temp stat then drops, per the
/// no-`n/a` policy).
pub fn host_cpu_temp() -> Option<f64> {
    let mut cands: Vec<(String, Option<i64>)> = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/sys/class/hwmon") {
        for e in entries.flatten() {
            let path = e.path();
            let name = std::fs::read_to_string(path.join("name"))
                .ok()
                .map(|s| s.trim().to_string());
            let temp = std::fs::read_to_string(path.join("temp1_input"))
                .ok()
                .and_then(|s| s.trim().parse::<i64>().ok());
            if let Some(n) = name {
                cands.push((n, temp));
            }
        }
    }
    parse_hwmon_cpu_temp(&cands)
}

/// r14: pure sensor selection — prefer k10temp, then coretemp, then any
/// sensor whose name contains "cpu" or "thermal"; the highest-priority
/// candidate with a readable temp1_input wins (millidegrees -> °C).
pub fn parse_hwmon_cpu_temp(cands: &[(String, Option<i64>)]) -> Option<f64> {
    let rank = |n: &str| -> u8 {
        let n = n.to_lowercase();
        if n.contains("k10temp") {
            0
        } else if n.contains("coretemp") {
            1
        } else if n.contains("cpu") || n.contains("thermal") {
            2
        } else {
            9
        }
    };
    let mut best: Option<(u8, f64)> = None;
    for (name, temp) in cands {
        let Some(t) = temp else { continue };
        let r = rank(name);
        if r == 9 {
            continue; // non-CPU sensor (nvme, NIC, wifi, ...)
        }
        let deg = *t as f64 / 1000.0;
        if best.map(|(br, _)| r < br).unwrap_or(true) {
            best = Some((r, deg));
        }
    }
    best.map(|(_, deg)| deg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hwmon_cpu_temp_prefers_k10temp() {
        let cands = vec![
            ("nvme".to_string(), Some(46850)),
            ("k10temp".to_string(), Some(77375)),
            ("r8169_0".to_string(), Some(45000)),
        ];
        assert_eq!(parse_hwmon_cpu_temp(&cands), Some(77.375));
    }

    #[test]
    fn parse_hwmon_cpu_temp_coretemp_fallback() {
        let cands = vec![
            ("coretemp".to_string(), Some(51230)),
            ("nvme".to_string(), Some(46850)),
        ];
        assert_eq!(parse_hwmon_cpu_temp(&cands), Some(51.23));
    }

    #[test]
    fn parse_hwmon_cpu_temp_none_when_no_cpu_sensor() {
        let cands = vec![
            ("nvme".to_string(), Some(46850)),
            ("iwlwifi_1".to_string(), Some(49000)),
        ];
        assert_eq!(parse_hwmon_cpu_temp(&cands), None);
    }

    #[test]
    fn parse_hwmon_cpu_temp_skips_unreadable() {
        let cands = vec![
            ("k10temp".to_string(), None),
            ("coretemp".to_string(), Some(60000)),
        ];
        assert_eq!(parse_hwmon_cpu_temp(&cands), Some(60.0));
    }

    #[test]
    fn ring_push_evicts_oldest() {
        let mut r = Ring::new(3);
        assert!(r.is_empty());
        r.push(1);
        r.push(2);
        r.push(3);
        assert_eq!(r.values(), vec![1, 2, 3]);
        r.push(4); // evicts 1
        assert_eq!(r.values(), vec![2, 3, 4]);
        assert_eq!(r.len(), 3);
        assert_eq!(r.last(), Some(&4));
        r.clear();
        assert!(r.is_empty());
    }

    #[test]
    fn ring_default_capacity() {
        let mut r: Ring<f64> = Ring::new(RING_CAP);
        assert_eq!(r.len(), 0);
        for i in 0..200 {
            r.push(i as f64);
        }
        assert_eq!(r.len(), RING_CAP);
        assert_eq!(r.values().first(), Some(&80.0)); // 200-120 oldest kept
        assert_eq!(r.last(), Some(&199.0));
    }

    /// r6: retained requests are capped — no matter how much history the
    /// endpoint serves, at most MAX_RETAINED_REQUESTS stay in RAM.
    #[test]
    fn apply_metrics_caps_retained_requests() {
        let mut app = App::new(vec![Instance::new("a", "http://a.invalid")]);
        let requests: Vec<Value> = (0..600)
            .map(|i| serde_json::json!({ "id": format!("req-{i}"), "prompt_tokens": i }))
            .collect();
        app.apply_metrics(0, &serde_json::json!({ "requests": requests }));
        assert_eq!(
            app.instances[0].requests.len(),
            MAX_RETAINED_REQUESTS,
            "retained requests must respect the RAM cap"
        );
    }

    /// r7: each poll's requests ACCUMULATE into the retained buffer —
    /// the engine only serves the most recent ~12 per poll, so two
    /// polls with different sets must both survive, newest first, with
    /// no duplicate ids.
    #[test]
    fn apply_metrics_accumulates_and_dedupes_across_polls() {
        let mut app = App::new(vec![Instance::new("a", "http://a.invalid")]);
        let poll1: Vec<Value> = (0..5)
            .rev()
            .map(|i| {
                serde_json::json!({
                    "id": format!("req-{i}"),
                    "path": "/v1/chat/completions",
                    "prompt_tokens": 100 + i,
                })
            })
            .collect();
        app.apply_metrics(0, &serde_json::json!({ "requests": poll1 }));
        assert_eq!(app.instances[0].requests.len(), 5);
        // Second poll: one repeated id (req-4, still serving) + new ids.
        let poll2: Vec<Value> = (3..9)
            .rev()
            .map(|i| {
                serde_json::json!({
                    "id": format!("req-{i}"),
                    "path": "/v1/completions",
                    "prompt_tokens": 200 + i,
                })
            })
            .collect();
        app.apply_metrics(0, &serde_json::json!({ "requests": poll2 }));
        let ids: Vec<&str> = app.instances[0]
            .requests
            .iter()
            .map(|r| r.id.as_str())
            .collect();
        // req-0..2 retained from poll 1, req-3..8 fresh from poll 2;
        // req-4 appears once (newest copy wins), newest first.
        assert_eq!(
            ids,
            vec![
                "req-8", "req-7", "req-6", "req-5", "req-4", "req-3", "req-2", "req-1", "req-0"
            ],
            "accumulated buffer must be newest-first and deduped by id"
        );
        // The repeated id keeps the NEWEST copy (poll-2 data).
        let r4 = app.instances[0]
            .requests
            .iter()
            .find(|r| r.id == "req-4")
            .unwrap();
        assert_eq!(
            r4.prompt_tokens,
            Some(204),
            "dedupe must keep the newest copy"
        );
    }

    fn sample_metrics() -> Value {
        serde_json::json!({
            "engine": {"model": "TestModel", "expert_slots": 900, "expert_total": 1000},
            "live": {"state": "idle", "tok_s": null, "prefill_tok_s_mean": null},
            "requests": [{
                "id": "r_1", "path": "/v1/chat/completions", "slot": 0,
                "time": 100.0, "duration_s": 2.0, "output_tokens": 100,
                "decode_tok_s": 250.0, "prompt_tokens": 500, "prompt_ms": 250.0
            }],
            "totals": {"requests": 5, "prompt": 5000, "written": 100, "since": 50},
            "hardware": {
                "cpu": 42.0, "ram_used": 1024.0, "ram_total": 2048.0,
                "gpus": [{
                    "index": 0, "util": 55, "temp": 48, "power": 120.0,
                    "power_limit": 360.0, "mem_used": 1000.0, "mem_total": 2000.0,
                    "pcie_rx_mb": 10.0, "pcie_tx_mb": 5.0, "sm_clock": 2800,
                    "mem_clock": 14000, "throttle": ""
                }]
            }
        })
    }

    #[test]
    fn apply_metrics_extracts_and_fills_rings() {
        let mut app = App::new(vec![Instance::new("t", "http://x")]);
        app.apply_metrics(0, &sample_metrics());
        let inst = app.active_instance();
        assert_eq!(inst.conn, ConnState::Live);
        assert_eq!(inst.model.as_deref(), Some("TestModel"));
        assert_eq!(inst.decode_tps, Some(250.0)); // fallback: last request
        assert_eq!(inst.prefill_tps, Some(2000.0)); // 500 tok / 0.25 s
        assert_eq!(inst.gpus.len(), 1);
        assert_eq!(inst.requests.len(), 1);
        assert_eq!(inst.totals.as_ref().unwrap().requests, 5);
        assert_eq!(
            inst.experts.as_ref().unwrap().vram,
            Some(0.9) // 900/1000 fallback
        );
        assert_eq!(app.rings.decode.len(), 1);
        assert_eq!(app.rings.gpu_util.len(), 1);
        // v3: ram history ring fed from hardware snapshot (1024/2048 = 50%).
        assert_eq!(app.rings.ram_util.len(), 1);
        assert_eq!(app.rings.ram_util.values(), vec![50.0]);
    }

    #[test]
    fn apply_slots_sets_expert_split() {
        let mut app = App::new(vec![Instance::new("t", "http://x")]);
        let slots = serde_json::json!([
            {"hit": {"vram": 0.9, "peer": 0.05, "cpu": 0.05}},
            {"hit": {"vram": 0.8, "peer": 0.1, "cpu": 0.1}}
        ]);
        app.apply_slots(0, &slots);
        let e = app.active_instance().experts.as_ref().unwrap();
        assert!((e.vram.unwrap() - 0.85).abs() < 1e-9);
        assert!((e.pcie.unwrap() - 0.075).abs() < 1e-9);
        assert!((e.ram.unwrap() - 0.075).abs() < 1e-9);
    }

    #[test]
    fn instance_cycle_wraps() {
        let mut app = App::new(vec![
            Instance::new("a", "http://a"),
            Instance::new("b", "http://b"),
        ]);
        app.cycle_instance(1);
        assert_eq!(app.active, 1);
        app.cycle_instance(1);
        assert_eq!(app.active, 0);
        app.cycle_instance(-1);
        assert_eq!(app.active, 1);
    }

    #[test]
    fn filters_work() {
        let mut app = App::new(vec![Instance::new("t", "http://x")]);
        app.apply_metrics(0, &sample_metrics());
        app.filter = "r_1".into();
        assert_eq!(app.filtered_requests().len(), 1);
        app.filter = "nomatch".into();
        assert_eq!(app.filtered_requests().len(), 0);
        app.filter = String::new();
        assert_eq!(app.filtered_requests().len(), 1);

        let logs = serde_json::json!({"lines": [
            {"id": 1, "lvl": "info", "msg": "a"},
            {"id": 2, "lvl": "warn", "msg": "b"},
            {"id": 3, "lvl": "error", "msg": "c"}
        ]});
        app.apply_logs(0, &logs);
        assert_eq!(app.filtered_log_lines().len(), 3);
        app.log_filter = LogFilter::Warnings;
        assert_eq!(app.filtered_log_lines().len(), 2);
    }

    #[test]
    fn err_classification() {
        assert_eq!(
            classify_err("unauthorized: HTTP 401"),
            ErrKind::Unauthorized
        );
        assert_eq!(classify_err("network: connection refused"), ErrKind::Other);
    }

    /// r13: logs-stream scrolling mirrors the r6 requests pattern —
    /// delta steps, page-sized steps via LOG_PAGE, Home/End jumps, and
    /// the offset stays clamped to a real line.
    #[test]
    fn logs_scroll_state_mirrors_requests() {
        let mut app = App::new(vec![Instance::new("t", "http://x")]);
        let logs = serde_json::json!({"lines": [
            {"id": 1, "lvl": "info", "msg": "a"},
            {"id": 2, "lvl": "warn", "msg": "b"},
            {"id": 3, "lvl": "error", "msg": "c"}
        ]});
        app.apply_logs(0, &logs);
        assert_eq!(app.log_scroll, 0);
        // Down steps toward newer; clamped at the last real line.
        app.scroll_logs(1);
        assert_eq!(app.log_scroll, 1);
        app.scroll_logs_bottom();
        assert_eq!(app.log_scroll, 2);
        // Over-scroll past either end clamps.
        app.scroll_logs(5);
        assert_eq!(app.log_scroll, 2);
        app.scroll_logs_top();
        assert_eq!(app.log_scroll, 0);
        app.scroll_logs(-5);
        assert_eq!(app.log_scroll, 0);
        // Page step size matches the requests table.
        assert_eq!(LOG_PAGE, REQ_PAGE);
        app.scroll_logs(LOG_PAGE as isize);
        assert_eq!(app.log_scroll, 2); // clamped to len - 1
    }

    /// r13: the swap fallback parses SwapTotal/SwapFree (kB) into bytes
    /// and rejects hosts without configured swap.
    #[test]
    fn meminfo_swap_parsing() {
        let text = "MemTotal:       16000000 kB\nSwapTotal:      65754108 kB\nSwapFree:       64274768 kB\n";
        let (used, total) = parse_meminfo_swap(text).expect("swap resolves");
        assert_eq!(total, 65754108.0 * 1024.0);
        assert_eq!(used, (65754108.0 - 64274768.0) * 1024.0);
        // No swap configured -> unresolvable (placeholder discipline).
        assert!(parse_meminfo_swap("SwapTotal: 0 kB\nSwapFree: 0 kB\n").is_none());
        // Missing fields -> unresolvable.
        assert!(parse_meminfo_swap("MemTotal: 16000000 kB\n").is_none());
    }

    /// r13: apply_metrics falls back to host /proc/meminfo when the
    /// engine reports `swap: null` — the swap meter inputs resolve to
    /// real numbers on swap-configured hosts and stay None elsewhere.
    #[test]
    fn apply_metrics_swap_proc_fallback() {
        let mut app = App::new(vec![Instance::new("t", "http://x")]);
        app.apply_metrics(
            0,
            &serde_json::json!({
                "hardware": { "cpu": 10.0 },
                "swap": null
            }),
        );
        let inst = app.active_instance();
        match host_swap() {
            Some((used, total)) => {
                assert_eq!(inst.swap_used, Some(used));
                assert_eq!(inst.swap_total, Some(total));
            }
            // No host swap -> placeholder discipline keeps them None.
            None => {
                assert_eq!(inst.swap_used, None);
                assert_eq!(inst.swap_total, None);
            }
        }
        // Engine-reported swap wins over the host fallback.
        let mut app2 = App::new(vec![Instance::new("t", "http://x")]);
        app2.apply_metrics(
            0,
            &serde_json::json!({
                "hardware": { "cpu": 10.0 },
                "swap": { "used": 1024.0, "total": 4096.0 }
            }),
        );
        let inst2 = app2.active_instance();
        assert_eq!(inst2.swap_used, Some(1024.0));
        assert_eq!(inst2.swap_total, Some(4096.0));
    }
}
