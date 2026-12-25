//! Install recipes for the apps Orbit knows how to install.
pub mod nova;
pub mod orbit;
pub mod phylax_dot;
pub mod rpcortex_studio;
pub mod starcast;
pub mod xmas_tui;
pub mod ytdl_ui;

use crate::engine::Sources;
use crate::host::Host;
use crate::recipe::Recipe;
use std::sync::Arc;

pub fn load(host: &Host, sources: &Arc<Sources>) -> Vec<Arc<dyn Recipe>> {
    vec![
        Arc::new(starcast::StarcastRecipe::new(host.clone(), sources.clone())),
        Arc::new(nova::NovaRecipe::new(host.clone(), sources.clone())),
        Arc::new(ytdl_ui::YtdlUiRecipe::new(host.clone(), sources.clone())),
        Arc::new(xmas_tui::XmasTuiRecipe::new(host.clone(), sources.clone())),
        Arc::new(rpcortex_studio::RpcortexStudioRecipe::new(host.clone(), sources.clone())),
        Arc::new(phylax_dot::PhylaxDotRecipe::new(host.clone(), sources.clone())),
        Arc::new(orbit::OrbitRecipe::new(host.clone(), sources.clone(), None)),
    ]
}
