// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/guild/components/{UploadDropZone,UploadSlotInfo}.tsx

use base::time::local_number;
use base::tr;
use css::{UploadDropZone as zone_styles, UploadSlotInfo as styles};
use icons::UploadIcon;
use state::user::locale_utils::get_formatting_locale;
use ui::Button;
use view::prelude::*;
use web::File;

#[component]
pub fn UploadDropZone(on_drop: Callback<Vec<File>>, description: Node, #[default(true)] accept_multiple: bool) -> Node {
    let is_dragging = use_state(|| false);
    let drag = move |is_over: bool| {
        move |event: DragEvent| {
            event.prevent_default();
            event.stop_propagation();
            is_dragging.set(is_over);
        }
    };
    let drop = move |event: DragEvent| {
        event.prevent_default();
        event.stop_propagation();
        is_dragging.set(false);
        let Some(list) = event.data_transfer().and_then(|data| data.files()) else { return };
        let most = if accept_multiple { list.length() } else { list.length().min(1) };
        let files: Vec<File> = (0..most).filter_map(|at| list.get(at)).collect();
        if !files.is_empty() {
            on_drop.call(files);
        }
    };
    jsx! {
        <div role="group" aria-label={tr!("Drag and drop area for file upload")} onDragOver={drag(true)} onDragLeave={drag(false)} onDrop={drop}
            className={cx![zone_styles::dropZone, (is_dragging.get(), zone_styles::dropZoneDragging)]} data-flx="guild.upload-drop-zone.drop-zone">
            <UploadIcon className={zone_styles::icon} data-flx="guild.upload-drop-zone.icon" />
            <p className={zone_styles::description} data-flx="guild.upload-drop-zone.description">{description}</p>
        </div>
    }
}

fn count_text(count: f64) -> String {
    if count.is_infinite() { "∞".into() } else { local_number(count, &get_formatting_locale(), "{}") }
}

#[component]
pub fn UploadSlotInfo(title: Node, current_count: usize, max_count: f64, description: Node, upload_button_text: Node, on_upload_click: Callback) -> Node {
    let button = |icon_flx: &'static str, button_flx: &'static str| jsx! {
        <Button onClick={on_upload_click.clone()} leftIcon={jsx! { <UploadIcon className={styles::icon} data-flx={icon_flx} /> }} data-flx={button_flx}>
            {upload_button_text.clone()}
        </Button>
    };
    jsx! {
        <div className={styles::container} data-flx="guild.upload-slot-info.container">
            <div className={styles::header} data-flx="guild.upload-slot-info.header">
                <div data-flx="guild.upload-slot-info.div">
                    <h3 className={styles::title} data-flx="guild.upload-slot-info.title">{title}</h3>
                    <div className={styles::stats} data-flx="guild.upload-slot-info.stats">
                        <span data-flx="guild.upload-slot-info.span">{count_text(current_count as f64)}{" / "}{count_text(max_count)}</span>
                    </div>
                </div>
                <div className={styles::uploadButtonDesktop} data-flx="guild.upload-slot-info.upload-button-desktop">
                    {button("guild.upload-slot-info.icon", "guild.upload-slot-info.button.upload-click")}
                </div>
            </div>
            <p className={styles::description} data-flx="guild.upload-slot-info.description">{description}</p>
            <div className={styles::uploadButtonMobile} data-flx="guild.upload-slot-info.upload-button-mobile">
                {button("guild.upload-slot-info.icon--2", "guild.upload-slot-info.button.upload-click--2")}
            </div>
        </div>
    }
}
