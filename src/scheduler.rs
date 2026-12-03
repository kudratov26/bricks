use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use chrono::Utc;

use crate::engine::Engine;
use crate::schedule::Schedule;

pub fn spawn(engine: Arc<Engine>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(15));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            match tick(&engine) {
                Ok(0) => {}
                Ok(count) => tracing::info!(count, "scheduler started routine runs"),
                Err(error) => tracing::error!(%error, "scheduler tick failed"),
            }
        }
    });
}

/// Check all enabled routines once and start the ones that are due. Public so
/// tests and operators can drive the scheduler deterministically.
pub fn tick(engine: &Arc<Engine>) -> Result<usize> {
    let state = engine.store.snapshot()?;
    let now = Utc::now();
    let mut due = Vec::new();
    for routine in &state.routines {
        if !routine.enabled {
            continue;
        }
        let Ok(schedule) = Schedule::parse(&routine.schedule) else {
            tracing::warn!(routine = %routine.name, schedule = %routine.schedule, "invalid routine schedule");
            continue;
        };
        if schedule.is_due(routine.last_run_at, now) {
            due.push(routine.id.clone());
        }
    }
    let mut started = 0;
    for routine_id in due {
        match engine.start_routine(&routine_id) {
            Ok(_) => started += 1,
            Err(error) => {
                tracing::error!(routine_id, %error, "failed to start routine");
            }
        }
    }
    Ok(started)
}
