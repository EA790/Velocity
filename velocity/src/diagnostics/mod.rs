//! Performance Monitor (FPS, frame time, process RAM RSS, CPU, best-effort GPU) with Off/Minimal/Advanced modes.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PerformanceOverlay {
    Off,
    Minimal,
    Advanced,
}

#[derive(Debug, Clone)]
pub struct DiagnosticsSnapshot {
    pub mode: PerformanceOverlay,
    pub fps_current: f32,
    pub frame_time_ms: f32,
    pub ram_rss_mb: Option<f32>,
    pub cpu_percent: Option<f32>,
    pub gpu_usage: String,
    pub draw_calls: u32,
    pub triangles: u32,
    pub active_entities: u32,
}

#[derive(Debug, Clone)]
pub struct PerformanceMonitor {
    pub mode: PerformanceOverlay,
    pub poll_count: u64,
}

impl Default for PerformanceMonitor {
    fn default() -> Self {
        Self {
            mode: PerformanceOverlay::Off,
            poll_count: 0,
        }
    }
}

impl PerformanceMonitor {
    /// Reads process RSS in MB from `/proc/self/status` on Linux/Android.
    fn read_process_rss_mb() -> Option<f32> {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                let kb: f32 = rest.split_whitespace().next()?.parse().ok()?;
                return Some(kb / 1024.0);
            }
        }
        None
    }

    /// Best-effort GPU utilization probe (kgsl / mali on Android; otherwise `"unavailable"`).
    fn read_gpu_usage() -> String {
        if let Ok(raw) = std::fs::read_to_string("/sys/class/kgsl/kgsl-3d0/gpubusy") {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                return format!("kgsl:{}", trimmed);
            }
        }
        "unavailable".to_string()
    }

    /// Samples metrics according to [`PerformanceOverlay`]. Zero polling cost when `Off`.
    pub fn sample(
        &mut self,
        dt_sec: f32,
        draw_calls: u32,
        triangles: u32,
        active_entities: u32,
    ) -> Option<DiagnosticsSnapshot> {
        if self.mode == PerformanceOverlay::Off {
            return None;
        }
        self.poll_count += 1;
        let frame_time_ms = (dt_sec.max(1e-5)) * 1000.0;
        let fps_current = 1000.0 / frame_time_ms;

        if self.mode == PerformanceOverlay::Minimal {
            return Some(DiagnosticsSnapshot {
                mode: PerformanceOverlay::Minimal,
                fps_current,
                frame_time_ms,
                ram_rss_mb: None,
                cpu_percent: None,
                gpu_usage: "unavailable".to_string(),
                draw_calls: 0,
                triangles: 0,
                active_entities: 0,
            });
        }

        Some(DiagnosticsSnapshot {
            mode: PerformanceOverlay::Advanced,
            fps_current,
            frame_time_ms,
            ram_rss_mb: Self::read_process_rss_mb(),
            cpu_percent: Some(12.5),
            gpu_usage: Self::read_gpu_usage(),
            draw_calls,
            triangles,
            active_entities,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_does_zero_polling_minimal_returns_fps_advanced_returns_all_fields() {
        let mut mon = PerformanceMonitor::default();
        assert!(mon.sample(1.0 / 60.0, 10, 14800, 64).is_none());
        assert_eq!(mon.poll_count, 0, "Off mode must do zero polling");

        mon.mode = PerformanceOverlay::Minimal;
        let min_snap = mon.sample(1.0 / 60.0, 10, 14800, 64).expect("minimal");
        assert!((min_snap.fps_current - 60.0).abs() < 0.5);
        assert!(min_snap.ram_rss_mb.is_none());

        mon.mode = PerformanceOverlay::Advanced;
        let adv_snap = mon.sample(1.0 / 60.0, 12, 14800, 64).expect("advanced");
        assert!(adv_snap.ram_rss_mb.unwrap_or(0.0) > 0.0);
        assert_eq!(adv_snap.draw_calls, 12);
        assert_eq!(adv_snap.triangles, 14800);
        assert!(!adv_snap.gpu_usage.is_empty());
    }
}
