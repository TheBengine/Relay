// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/state/TextareaAttachmentUploadCancellation.ts

use base::Id;
use host::http::Abort;
use indexmap::IndexMap;

pub trait CancellableTextareaAttachmentUpload {
    fn channel_id(&self) -> Id;
    /// Ends the request that several files share.
    fn request_abort_controller(&self) -> &Abort;
}

pub struct TextareaAttachmentCancellationPlan<U> {
    pub cancelled: Vec<(u64, U)>,
    pub request_controllers_to_abort: Vec<Abort>,
    pub channel_ids: Vec<Id>,
}

/// A shared request ends only when none of its files is wanted any more.
pub fn plan_textarea_attachment_cancellation<U: CancellableTextareaAttachmentUpload + Clone>(
    uploads: &IndexMap<u64, U>,
    attachment_ids: &[u64],
) -> TextareaAttachmentCancellationPlan<U> {
    let mut plan = TextareaAttachmentCancellationPlan { cancelled: Vec::new(), request_controllers_to_abort: Vec::new(), channel_ids: Vec::new() };
    for id in attachment_ids {
        let Some(upload) = uploads.get(id).filter(|_| !plan.cancelled.iter().any(|(known, _)| known == id)) else { continue };
        plan.cancelled.push((*id, upload.clone()));
        if !plan.channel_ids.contains(&upload.channel_id()) {
            plan.channel_ids.push(upload.channel_id());
        }
        if !plan.request_controllers_to_abort.contains(upload.request_abort_controller()) {
            plan.request_controllers_to_abort.push(upload.request_abort_controller().clone());
        }
    }
    for (id, upload) in uploads {
        if !plan.cancelled.iter().any(|(known, _)| known == id) {
            plan.request_controllers_to_abort.retain(|controller| controller != upload.request_abort_controller());
        }
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct Upload(Id, Abort);
    impl CancellableTextareaAttachmentUpload for Upload {
        fn channel_id(&self) -> Id {
            self.0
        }
        fn request_abort_controller(&self) -> &Abort {
            &self.1
        }
    }

    #[test]
    fn a_shared_request_goes_on_for_the_others() {
        let (shared, own) = (Abort::new(), Abort::new());
        let uploads: IndexMap<u64, Upload> =
            [(1, Upload(Id(7), shared.clone())), (2, Upload(Id(7), shared.clone())), (3, Upload(Id(8), own.clone()))].into();
        let plan = plan_textarea_attachment_cancellation(&uploads, &[1, 1, 3, 9]);
        assert_eq!(plan.cancelled.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [1, 3]);
        assert_eq!(plan.channel_ids, [Id(7), Id(8)]);
        assert!(plan.request_controllers_to_abort == [own]);
        assert!(plan_textarea_attachment_cancellation(&uploads, &[2, 1]).request_controllers_to_abort == [shared]);
    }
}
