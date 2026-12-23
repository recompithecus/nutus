//! Cached models survive a policy change. Permissions and order never do.
use crate::{AllFailed, Chain, EngineError, Entry, Event, Reach, Read, Source};
use denial_ai_providers::{
    Access, Capability, Context, Failure, Fit, Network, Plan, Registry, Request, Service,
};
use image::RgbaImage;
use std::time::{Duration, Instant};

impl Source {
    // The OCR engines available today are local. A text-only chat model is
    // not an OCR-with-word-quads endpoint. Never send a screenshot to one.
    pub(crate) fn entries<'a>(
        registry: &'a Registry,
        engines: &[Entry],
        interactive: bool,
    ) -> std::io::Result<Plan<'a>> {
        registry.resolve(
            Capability::Ocr,
            Request {
                context: Some(Context::MarkupRedact),
                service: Service::Markup,
                interactive,
            },
            Network::Online,
            |route| {
                if engines
                    .iter()
                    .any(|e| e.route == route.id() && e.reach == route.reach && e.engine.boxes())
                {
                    Ok(())
                } else {
                    Err(Fit::Unsupported)
                }
            },
            |_, _| Access::Missing,
        )
    }
}
impl Chain {
    /// Use an explicit configuration and runtime folder in a standalone host.
    pub fn with_providers(
        mut self,
        config: &str,
        runtime: std::path::PathBuf,
    ) -> std::io::Result<Self> {
        self.registry = Some(std::sync::Arc::new(Registry::parse(config, runtime)?));
        Ok(self)
    }
    pub fn markup_redact(
        &mut self,
        img: &RgbaImage,
        interactive: bool,
        on_event: &mut dyn FnMut(&Event),
    ) -> Result<Read, AllFailed> {
        let _priority = crate::priority::foreground().ok();
        if let Some(registry) = self.registry.clone() {
            return self.read_policy(&registry, img, interactive, on_event);
        }
        let registry = match Registry::load() {
            Ok(Some(r)) => r,
            Ok(None) => {
                // No registry file: preserve the built-in order, even for a
                // standalone command without an XDG runtime directory.
                let runtime = std::env::var_os("XDG_RUNTIME_DIR")
                    .map(std::path::PathBuf::from)
                    .filter(|p| p.is_absolute());
                let Some(runtime) = runtime else {
                    return self.run(
                        img,
                        &crate::engine::Request {
                            limit: Reach::Phone,
                            need_boxes: true,
                        },
                        on_event,
                    );
                };
                Registry::parse(crate::source::DEFAULT_ORDER, runtime)
                    .map_err(|_| AllFailed(vec![]))?
            }
            Err(_) => return Err(AllFailed(vec![])),
        };
        self.read_policy(&registry, img, interactive, on_event)
    }
    fn read_policy(
        &mut self,
        registry: &Registry,
        img: &RgbaImage,
        interactive: bool,
        on_event: &mut dyn FnMut(&Event),
    ) -> Result<Read, AllFailed> {
        let mut plan =
            Source::entries(registry, &self.entries, interactive).map_err(|_| AllFailed(vec![]))?;
        let mut budgets = Vec::new();
        let mut order = Vec::new();
        for r in plan.routes() {
            let i = self
                .entries
                .iter()
                .position(|e| e.route == r.id() && e.reach == r.reach && e.engine.boxes())
                .ok_or_else(|| AllFailed(vec![]))?;
            let e = &mut self.entries[i];
            budgets.push((i, e.budget));
            if let Some(ms) = r.timeout_ms {
                let budget = Duration::from_millis(ms);
                e.budget = if interactive {
                    budget
                } else {
                    budget.min(e.budget)
                };
            }
            order.push(i);
        }
        let start = Instant::now();
        let result = self.attempt(img, &order, &mut |event| {
            if let Event::Failover { error, .. } = event {
                let _ = plan.failed(reason(error));
            }
            on_event(event)
        });
        for (i, budget) in budgets {
            self.entries[i].budget = budget;
        }
        if let Err(failed) = &result
            && let Some((_, error)) = failed.0.last()
        {
            let _ = plan.failed(reason(error));
        }
        let _ = plan.report(start.elapsed().as_millis() as u64);
        result
    }
}
fn reason(error: &EngineError) -> Failure {
    match error {
        EngineError::Unreachable(_) => Failure::Unreachable,
        EngineError::Timeout(_) => Failure::Timeout,
        EngineError::Auth(_) => Failure::KeyRefused,
        EngineError::ServerError(_) => Failure::Server,
        EngineError::RateLimited(_) => Failure::RateLimited { retry_at: 0 },
        EngineError::Failed(_) | EngineError::NoModel(_) => Failure::Engine,
    }
}

#[cfg(test)]
#[path = "routing_tests.rs"]
mod tests;
