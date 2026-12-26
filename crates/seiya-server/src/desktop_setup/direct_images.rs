//! Image-only entry point for the main desktop conversation.
use super::{failure, Setup};
use crate::image_jobs::Command;
use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use std::sync::{atomic::Ordering, Arc};

impl Setup {
    // Called with the desktop operation permit, before mounting a legacy host.
    pub(super) async fn release_direct_images(&self) -> bool {
        let mut images = self.direct_images.lock().await;
        if images.as_ref().is_some_and(|broker| !broker.can_release()) {
            return false;
        }
        images.take();
        true
    }
}

pub(super) async fn control(
    State(s): State<Arc<Setup>>,
    headers: HeaderMap,
    Json(command): Json<Command>,
) -> Response {
    if !super::ollama_direct::same_origin(&s, &headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if matches!(command, Command::Session {}) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let mut slot = s.direct_images.lock().await;
    if *s.shutdown.borrow() {
        return StatusCode::GONE.into_response();
    }
    if slot.is_none() {
        let Ok(_permit) = s.operation.try_acquire() else {
            return failure("operation_busy");
        };
        // A legacy host uses the same durable registry and may still own it.
        // Never await its control lock while holding the image registry lock.
        if s.control.try_lock().map_or(true, |c| c.stop.is_some()) {
            return failure("images_advanced_host_active");
        }
        let Ok(Some((profile, _))) = s.adapter.saved_host() else {
            return failure("images_profile_unavailable");
        };
        match crate::image_web::desktop_image_broker(
            &profile,
            s.operation.clone(),
            s.direct_uncertain.clone(),
        ) {
            Ok(broker) => *slot = Some(broker),
            Err(_) => return failure("images_profile_unavailable"),
        }
    }
    if matches!(command, Command::Submit { .. }) && s.direct_uncertain.load(Ordering::Acquire) {
        return failure("image_cleanup_unconfirmed");
    }
    crate::prepared_web::image_response(slot.as_ref().unwrap().control(command))
}
