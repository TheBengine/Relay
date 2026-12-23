// SPDX-License-Identifier: AGPL-3.0-or-later
// From fluxer_app/src/features/messaging/components/modals/ImageCropModal.tsx

//! Moving pictures cannot be cut yet: the source has a worker for them. They can be taken as they are.

use super::file_picker::read_blob_bytes;
use super::image_crop_geometry::{Crop, Point, Size};
use super::image_formats::is_animated;
use super::upload::format_file_size;
use base::{texts, tr};
use css::ImageCropModal as styles;
use host::log::Logger;
use icons::{ArrowClockwiseIcon, ImageSquareIcon, Weight};
use std::cell::Cell;
use std::rc::Rc;
use ui::components::slider::Slider;
use ui::dialogs::alerts::show_generic_error_modal;
use ui::dialogs::{modal, ModalSize};
use ui::utils::modal_utils::use_pop_owning_modal;
use ui::{Button, ButtonVariant, Trans};
use ui_base::focus_ring::FocusRing;
use view::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web::{Blob, CanvasRenderingContext2d, HtmlCanvasElement, HtmlImageElement, Response};

const LOGGER: Logger = Logger::new("ImageCropModal");
const MIN_ZOOM: f64 = 1.0;
const MAX_ZOOM: f64 = 3.0;

fn said(text: impl Into<Str>) -> Node {
    let text = text.into();
    jsx! { <Trans>{text}</Trans> }
}

enum Failed {
    /// Larger than what is allowed, although it is cut.
    TooLarge,
    Other(JsValue),
}
impl From<JsValue> for Failed {
    fn from(error: JsValue) -> Self {
        Self::Other(error)
    }
}

async fn bytes_of(url: &str) -> Result<Vec<u8>, JsValue> {
    let response: Response = JsFuture::from(dom::window().fetch_with_str(url)).await?.unchecked_into();
    if !response.ok() {
        return Err("Failed to fetch image data".into());
    }
    let blob: Blob = JsFuture::from(response.blob()?).await?.unchecked_into();
    read_blob_bytes(&blob).await
}

async fn export(image: &HtmlImageElement, image_url: &str, crop: Crop, max: Size, size_limit: f64) -> Result<Blob, Failed> {
    if is_animated(&bytes_of(image_url).await?) {
        return Err(Failed::Other("Moving pictures cannot be cut yet".into()));
    }
    let drawing = crop.drawing(image.natural_width().into(), max);
    let canvas: HtmlCanvasElement = dom::document().create_element("canvas")?.unchecked_into();
    canvas.set_width(drawing.canvas.width.round() as u32);
    canvas.set_height(drawing.canvas.height.round() as u32);
    let context: CanvasRenderingContext2d = canvas.get_context("2d")?.ok_or(JsValue::from("No canvas context"))?.unchecked_into();
    context.rotate(f64::from(crop.rotation).to_radians())?;
    let (source, target) = (drawing.source, drawing.target);
    context.draw_image_with_html_image_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
        image,
        source.x,
        source.y,
        drawing.source_size.width,
        drawing.source_size.height,
        target.x,
        target.y,
        drawing.target_size.width,
        drawing.target_size.height,
    )?;
    let drawn = js_sys::Promise::new(&mut |done, failed| {
        if canvas.to_blob_with_type(&done, "image/png").is_err() {
            let _ = failed.call0(&JsValue::NULL);
        }
    });
    let blob: Blob = JsFuture::from(drawn).await?.dyn_into().map_err(|_| JsValue::from("Canvas toBlob failed"))?;
    if blob.size() > size_limit {
        return Err(Failed::TooLarge);
    }
    Ok(blob)
}

/// `max`: the picture that comes out is no larger. `height_ratios`: a second slider makes the frame lower or higher.
#[component]
pub fn ImageCropModal(
    image_url: Str,
    on_crop_complete: Callback<Blob>,
    on_skip: Option<Callback>,
    title: Node,
    description: Node,
    save_button_label: Node,
    error_message: Str,
    aspect_ratio: f64,
    round: bool,
    max: Size,
    size_limit_bytes: f64,
    #[default((1.0, 1.0))] height_ratios: (f64, f64),
    can_skip_original: Option<Callback<Size, bool>>,
) -> Node {
    let close = use_pop_owning_modal();
    let image = use_ref(|| None::<HtmlElement>);
    let container = use_ref(|| None::<HtmlElement>);
    let crop = use_state(|| None::<Crop>);
    // Where the pointer took hold, seen from the picture's place.
    let held = use_ref(|| None::<Point>);
    let is_processing = use_state(|| false);
    let load_error = use_state(|| false);
    let is_skip_allowed = use_state(|| false);
    let resets = use_state(|| 0u32);
    let is_open = use_memo((), || Rc::new(Cell::new(true)));
    use_effect((), with!((is_open) move || move || is_open.set(false)));

    let shape = if round { 1.0 } else { aspect_ratio };
    let has_height_slider = !round && height_ratios.0 < height_ratios.1;
    let element = move || image.get().map(|image| image.unchecked_into::<HtmlImageElement>());
    let natural = move |image: &HtmlImageElement| Size { width: image.natural_width().into(), height: image.natural_height().into() };
    let layout = move |height_ratio: f64| {
        let (image, container) = (element()?, container.get()?);
        let place = container.get_bounding_client_rect();
        let height_ratio = if has_height_slider { height_ratio.clamp(height_ratios.0, height_ratios.1) } else { 1.0 };
        Crop::fitted(natural(&image), Size { width: place.width(), height: place.height() }, shape, height_ratio)
    };
    let begin = use_latest(with!((can_skip_original, on_skip) move |()| {
        let Some(image) = element() else { return };
        let size = natural(&image);
        is_skip_allowed.set(on_skip.is_some() && can_skip_original.as_ref().is_none_or(|can| can.call(size)));
        let height_ratio = untracked(|| crop.get()).map_or(1.0, |crop| crop.height_ratio);
        if let Some(fitted) = layout(height_ratio) {
            crop.set(Some(fitted));
        }
    }));
    use_effect(image_url.clone(), move || {
        load_error.set(false);
    });
    use_effect((), with!((begin) move || {
        let window = dom::window();
        let moved = Listener::new(&window, "mousemove", move |e: web::MouseEvent| {
            let (Some(held), Some(now)) = (held.get(), untracked(|| crop.get())) else { return };
            crop.set(Some(now.moved_to(Point { x: f64::from(e.client_x()) - held.x, y: f64::from(e.client_y()) - held.y })));
        });
        let released = Listener::new(&window, "mouseup", move |_: web::MouseEvent| held.set(None));
        let resized = Listener::new(&window, "resize", move |_: web::Event| begin.call(()));
        move || drop((moved, released, resized))
    }));
    // Letting go of a slider outside of the window does not click there.
    use_effect((), || {
        let sliding = Rc::new(Cell::new(false));
        let document = dom::document();
        let started = Listener::new(&document, "slider-drag-start", with!((sliding) move |_: web::Event| sliding.set(true)));
        let ended = Listener::new(&document, "slider-drag-end", with!((sliding) move |_: web::Event| {
            let sliding = sliding.clone();
            view::set_timeout(50, move || sliding.set(false));
        }));
        let clicked = Listener::with(&dom::window(), "click", Listen::CAPTURE, move |e: web::MouseEvent| {
            if sliding.get() {
                e.stop_propagation();
            }
        });
        move || drop((started, ended, clicked))
    });

    let hold = move |e: MouseEvent| {
        if e.button() != 0 {
            return;
        }
        e.prevent_default();
        let at = untracked(|| crop.get()).map(|crop| crop.at).unwrap_or_default();
        held.set(Some(Point { x: f64::from(e.client_x()) - at.x, y: f64::from(e.client_y()) - at.y }));
    };
    let zoom = move |zoom: f64| {
        if let Some(now) = untracked(|| crop.get()) {
            crop.set(Some(now.zoomed(zoom.clamp(MIN_ZOOM, MAX_ZOOM))));
        }
    };
    let set_height = move |ratio: f64| {
        if let (Some(now), Some(fitted)) = (untracked(|| crop.get()), layout(ratio)) {
            crop.set(Some(Crop { zoom: now.zoom, rotation: now.rotation, ..fitted }.moved_to(now.at)));
        }
    };
    let rotate = move || {
        if let Some(now) = untracked(|| crop.get()) {
            crop.set(Some(now.rotated()));
        }
    };
    let reset = move || {
        if let Some(fitted) = layout(1.0) {
            crop.set(Some(fitted));
            resets.update(|resets| *resets += 1);
        }
    };
    let skip = with!((on_skip, close) move || {
        if let Some(on_skip) = &on_skip {
            on_skip.run();
        }
        close.run();
    });
    let can_skip = on_skip.is_some() && is_skip_allowed.get();
    let save = with!((skip, close, image_url) move || {
        let (Some(image), Some(now)) = (element(), untracked(|| crop.get())) else { return };
        if can_skip && !now.has_edits() && now.covers_the_picture() {
            skip();
            return;
        }
        is_processing.set(true);
        let (is_open, close, image_url) = (is_open.clone(), close.clone(), image_url.clone());
        let (on_crop_complete, error_message) = (on_crop_complete.clone(), error_message.clone());
        view::spawn(async move {
            let cut = export(&image, &image_url, now, max, size_limit_bytes).await;
            if !is_open.get() {
                return;
            }
            is_processing.set(false);
            let message = match cut {
                Ok(blob) => {
                    on_crop_complete.call(blob);
                    close.run();
                    return;
                }
                Err(Failed::TooLarge) => tr!(
                    "Cropped image is too large. Choose a smaller area or a smaller file (max {maxSizeLabel}).",
                    maxSizeLabel = format_file_size(size_limit_bytes)
                ),
                Err(Failed::Other(error)) => {
                    LOGGER.error(format!("Error cropping image: {error:?}"));
                    error_message
                }
            };
            show_generic_error_modal(Some(tr!("Couldn't crop image")), message);
        });
    });

    let now = crop.get();
    let busy = is_processing.get();
    let Point { x, y } = now.map(|crop| crop.at).unwrap_or_default();
    let turn = now.map_or(0, |crop| crop.rotation);
    let shown = now.map(|crop| crop.shown());
    let (width, height) = (shown.map(|size| px(size.width)), shown.map(|size| px(size.height)));
    let image_style = style! {
        "opacity" => if now.is_some() { "1" } else { "0" },
        "transform" => format!("translate3d(calc(-50% + {x}px), calc(-50% + {y}px), 0) rotate({turn}deg)"),
        "width" => width.clone(),
        "height" => height.clone(),
        "min-width" => width,
        "min-height" => height,
    };
    let overlay = now.map(|Crop { frame, .. }| {
        let size = style! { "width" => px(frame.width), "height" => px(frame.height) };
        if round {
            jsx! {
                <div aria-hidden="true" className={styles::roundOverlay} data-flx="messaging.image-crop-modal.round-overlay">
                    <div className={styles::roundMask} style={size} data-flx="messaging.image-crop-modal.round-mask" />
                </div>
            }
        } else {
            jsx! { <div className={styles::overlayRect} style={size} aria-hidden="true" data-flx="messaging.image-crop-modal.overlay-rect" /> }
        }
    });
    let slider_key = resets.get();
    let has_edits = now.is_some_and(|crop| crop.has_edits());
    jsx! {
        <modal::Root size={ModalSize::Medium} onClose={close.clone()} data-flx="messaging.image-crop-modal.modal-root">
            <modal::Header title={title} onClose={close.clone()} data-flx="messaging.image-crop-modal.modal-header" />
            <modal::Content className={styles::content} data-flx="messaging.image-crop-modal.content">
                <div className={styles::description} data-flx="messaging.image-crop-modal.description">{description}</div>
                <div className={styles::cropperContainer} ref={container} data-flx="messaging.image-crop-modal.cropper-container">
                    <img ref={image} src={image_url} alt={tr!("Crop preview")} className={styles::image} style={image_style}
                        onLoad={move || begin.call(())} onError={move || load_error.set(true)} onMouseDown={hold} draggable="false"
                        crossorigin="anonymous" data-flx="messaging.image-crop-modal.image.mouse-down" />
                    {overlay}
                </div>
                <div className={styles::controlsContainer} data-flx="messaging.image-crop-modal.controls-container">
                    <div className={styles::sliderGroup} data-flx="messaging.image-crop-modal.slider-group">
                        <div className={styles::sliderContainer} data-flx="messaging.image-crop-modal.slider-container">
                            <div className={styles::sliderLabel} data-flx="messaging.image-crop-modal.slider-label">{said("Zoom")}</div>
                            <div className={styles::zoomSliderContainer} role="none" onMouseDown={|e: MouseEvent| e.stop_propagation()}
                                data-flx="messaging.image-crop-modal.zoom-slider-container.stop-propagation">
                                <ImageSquareIcon size={12} weight={Weight::Fill} className={styles::zoomIconSmall}
                                    data-flx="messaging.image-crop-modal.zoom-icon-small" />
                                <div className={styles::sliderWrapper} data-flx="messaging.image-crop-modal.slider-wrapper">
                                    <Slider key={slider_key} value={now.map_or(1.0, |crop| crop.zoom)} minValue={MIN_ZOOM} maxValue={MAX_ZOOM}
                                        factoryDefaultValue={1.0} step={0.01} onValueChange={zoom} asValueChanges={zoom} defaultValue={1.0}
                                        data-flx="messaging.image-crop-modal.slider" />
                                </div>
                                <ImageSquareIcon size={24} weight={Weight::Fill} className={styles::zoomIconLarge}
                                    data-flx="messaging.image-crop-modal.zoom-icon-large" />
                            </div>
                        </div>
                        {has_height_slider.then(|| jsx! {
                            <div className={styles::sliderContainer} data-flx="messaging.image-crop-modal.slider-container--2">
                                <div className={styles::sliderLabel} data-flx="messaging.image-crop-modal.slider-label--2">{said("Height")}</div>
                                <div className={styles::heightSliderContainer} role="none" onMouseDown={|e: MouseEvent| e.stop_propagation()}
                                    data-flx="messaging.image-crop-modal.height-slider-container.stop-propagation">
                                    <div className={styles::heightIconShort} aria-hidden="true" data-flx="messaging.image-crop-modal.height-icon-short" />
                                    <div className={styles::sliderWrapper} data-flx="messaging.image-crop-modal.slider-wrapper--2">
                                        <Slider key={slider_key} value={now.map_or(1.0, |crop| crop.height_ratio)}
                                            minValue={height_ratios.0} maxValue={height_ratios.1} factoryDefaultValue={1.0} step={0.01}
                                            onValueChange={set_height} asValueChanges={set_height} defaultValue={1.0}
                                            data-flx="messaging.image-crop-modal.slider--2" />
                                    </div>
                                    <div className={styles::heightIconTall} aria-hidden="true" data-flx="messaging.image-crop-modal.height-icon-tall" />
                                </div>
                            </div>
                        })}
                    </div>
                    <FocusRing offset={-2.0} enabled={!busy} data-flx="messaging.image-crop-modal.focus-ring">
                        <button type="button" className={styles::rotateButton} onClick={rotate} disabled={busy} aria-label={tr!("Rotate clockwise")}
                            data-flx="messaging.image-crop-modal.rotate-button">
                            <ArrowClockwiseIcon size={24} weight={Weight::Regular} className={styles::rotateIcon}
                                data-flx="messaging.image-crop-modal.rotate-icon" />
                        </button>
                    </FocusRing>
                </div>
            </modal::Content>
            <modal::Footer data-flx="messaging.image-crop-modal.modal-footer">
                <Button variant={ButtonVariant::Secondary} onClick={reset} disabled={busy || !has_edits}
                    data-flx="messaging.image-crop-modal.button.reset">{said("Reset")}</Button>
                <Button variant={ButtonVariant::Secondary} onClick={move || close.run()}
                    data-flx="messaging.image-crop-modal.button.cancel">{said(texts::CANCEL)}</Button>
                {can_skip.then(|| jsx! {
                    <Button variant={ButtonVariant::Secondary} onClick={skip} disabled={busy}
                        data-flx="messaging.image-crop-modal.button.skip">{said("Skip cropping")}</Button>
                })}
                <Button onClick={save} disabled={busy || load_error.get()} submitting={busy}
                    data-flx="messaging.image-crop-modal.button.save">{save_button_label}</Button>
            </modal::Footer>
        </modal::Root>
    }
}
