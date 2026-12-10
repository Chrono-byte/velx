use block2::RcBlock;
use objc2::{AnyThread, runtime::AnyClass};
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSArray, NSDictionary, NSError};
use objc2_screen_capture_kit::{
    SCContentFilter, SCScreenshotManager, SCShareableContent, SCStreamConfiguration,
};
use std::{sync::mpsc, time::Duration};

pub(in crate::platform) fn capture(
    id: u32,
    width: u32,
    height: u32,
) -> Result<image::RgbaImage, String> {
    if AnyClass::get(c"SCScreenshotManager").is_none() {
        return Err("Screenshots require macOS 14 or newer.".into());
    }
    let (send, receive) = mpsc::channel();
    let completion = RcBlock::new(
        move |content: *mut SCShareableContent, error: *mut NSError| {
            // SAFETY: ScreenCaptureKit owns both optional objects for this callback.
            let (content, error) = unsafe { (content.as_ref(), error.as_ref()) };
            if let Some(content) = content {
                let send_image = send.clone();
                let image_ready = RcBlock::new(move |image: *mut CGImage, error: *mut NSError| {
                    // SAFETY: ScreenCaptureKit owns both optional objects for this callback.
                    let (image, error) = unsafe { (image.as_ref(), error.as_ref()) };
                    let result = image
                        .ok_or_else(|| message(error, "ScreenCaptureKit returned no image."))
                        .and_then(decode_image);
                    let _ = send_image.send(result);
                });
                if let Err(error) = request_image(content, id, width, height, &image_ready) {
                    let _ = send.send(Err(error));
                }
            } else {
                let _ = send.send(Err(message(
                    error,
                    "Allow Velx to record the screen in System Settings.",
                )));
            }
        },
    );
    // SAFETY: The block has ScreenCaptureKit's callback signature and owns its captured values.
    unsafe { SCShareableContent::getShareableContentWithCompletionHandler(&completion) };
    receive
        .recv_timeout(Duration::from_secs(30))
        .map_err(|_| "ScreenCaptureKit did not respond.")?
}

fn request_image(
    content: &SCShareableContent,
    id: u32,
    width: u32,
    height: u32,
    completion: &block2::DynBlock<dyn Fn(*mut CGImage, *mut NSError)>,
) -> Result<(), String> {
    // SAFETY: content came from ScreenCaptureKit. The filter and configuration
    // are new objects used with the display provided by that same callback.
    unsafe {
        let displays = content.displays();
        let display = displays
            .iter()
            .find(|display| display.displayID() == id)
            .ok_or("The selected display was disconnected.")?;
        let filter = SCContentFilter::initWithDisplay_excludingWindows(
            SCContentFilter::alloc(),
            &display,
            &NSArray::new(),
        );
        let configuration = SCStreamConfiguration::new();
        configuration.setWidth(width as usize);
        configuration.setHeight(height as usize);
        configuration.setShowsCursor(false);
        SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
            &filter,
            &configuration,
            Some(completion),
        );
    }
    Ok(())
}

fn decode_image(image: &CGImage) -> Result<image::RgbaImage, String> {
    let bitmap = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), image);
    // SAFETY: No bitmap encoding properties are supplied.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .ok_or("Could not encode the captured image.")?;
    image::load_from_memory_with_format(&png.to_vec(), image::ImageFormat::Png)
        .map(image::DynamicImage::into_rgba8)
        .map_err(|error| error.to_string())
}

fn message(error: Option<&NSError>, fallback: &str) -> String {
    error.map_or_else(
        || fallback.to_owned(),
        |error| error.localizedDescription().to_string(),
    )
}
