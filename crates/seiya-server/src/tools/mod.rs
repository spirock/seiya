//! Seiya's own tool catalog and project-scoped execution boundaries.
//! Adding a descriptor does not grant filesystem, network or process access.
pub(crate) mod catalog;
#[cfg(target_os = "macos")]
pub(crate) mod search_web;
#[cfg(target_os = "macos")]
mod terminal_web;

#[cfg(any(test, target_os = "macos"))]
mod approval;
#[cfg(target_os = "macos")]
pub(crate) mod opencode_web;
#[cfg(any(all(test, unix), target_os = "macos"))]
mod text_flow;
#[cfg(any(all(test, unix), target_os = "macos"))]
mod text_project;
#[cfg(any(test, target_os = "macos"))]
pub(crate) mod text_proposal;
#[cfg(any(all(test, unix), target_os = "macos"))]
pub(crate) mod text_web;
#[cfg(any(all(test, unix), target_os = "macos"))]
#[path = "rune_diff/myers.rs"]
#[rustfmt::skip]
mod rune_diff;
