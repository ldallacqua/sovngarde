//! The curator's side: the release candidate's distant world, whole or one step at a time (`curate lod`).

use crate::constants::LAB_PROFILE;
use crate::events::StepContext;
use crate::workspace::Layout;
use crate::{Result, hardware, launch, pgpatcher, settings, update_records};

use super::{Quality, Run, State, Step};

/// The detail this PC's graphics preset asks for.
fn quality() -> Quality {
    Quality::for_preset(settings::load().graphics_preset.resolve(hardware::gpu_cached()))
}

/// `steps`, or every one when none is named, in the order they run.
fn in_order(steps: &[Step]) -> Vec<Step> {
    Step::ALL.into_iter().filter(|s| steps.is_empty() || steps.contains(s)).collect()
}

/// Which steps are up to date with the lab.
pub fn check(layout: &Layout, steps: &[Step]) -> Result<Vec<(Step, State)>> {
    let quality = quality();
    in_order(steps).into_iter().map(|s| Ok((s, super::state(layout, LAB_PROFILE, s, quality)?))).collect()
}

/// Make them for `Curation`. PGPatcher runs before TexGen when its output is out of date: both programs of DynDOLOD
/// read it.
pub fn make(ctx: &StepContext, layout: &Layout, steps: &[Step]) -> Result<Vec<Run>> {
    let quality = quality();
    launch::close_mo2_first(layout, "The distant world")?;
    update_records::apply(ctx, layout, LAB_PROFILE)?;
    let mut runs = Vec::new();
    for step in in_order(steps) {
        ctx.check_cancelled()?;
        let patchers = &pgpatcher::DEFAULT_PATCHERS;
        if step == Step::Textures && !pgpatcher::is_current(layout, LAB_PROFILE, patchers) {
            pgpatcher::run(ctx, layout, LAB_PROFILE, patchers)?;
        }
        runs.push(super::run(ctx, layout, LAB_PROFILE, step, quality)?);
    }
    Ok(runs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_steps_run_in_their_order() {
        assert_eq!(in_order(&[]), Step::ALL);
        assert_eq!(in_order(&[Step::Objects, Step::Ground]), [Step::Ground, Step::Objects]);
    }
}
