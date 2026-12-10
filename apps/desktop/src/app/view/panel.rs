use super::*;
impl View {
    #[cfg(target_os = "macos")]
    pub(super) fn panel_surface(
        &mut self,
        _: toolbar::Panel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        // The native window is the input region on AppKit.
        let bounds = Bounds::new(point(px(0.), px(0.)), window.viewport_size());
        if self
            .input_regions
            .borrow_mut()
            .update(&[bounds], window.scale_factor())
        {
            crate::platform::input_region(window, &[bounds]);
        }
        self.panel(window, cx).into_any_element()
    }

    #[cfg(not(target_os = "macos"))]
    pub(super) fn panel_surface(
        &mut self,
        panel: toolbar::Panel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let Some((_, bar)) = self.app.read(cx).popout.as_ref() else {
            return div().into_any_element();
        };
        let bar = *bar;
        let desired = panel.size();
        let extent = window.viewport_size();
        let panel_size = size(
            desired.width.min(extent.width),
            desired
                .height
                .min((extent.height - bar.size.height - px(16.)).max(px(1.))),
        );
        let region = self.input_regions.clone();
        // Reserve the bar and its gap inside the anchored element. GPUI
        // flips the entire element above the bar when it cannot fit below.
        gpui::anchored()
            .position(bar.origin)
            .child(
                div()
                    .w(panel_size.width)
                    .h(panel_size.height + bar.size.height + px(16.))
                    .pt(bar.size.height + px(8.))
                    .pb(px(8.))
                    .child(
                        div()
                            .relative()
                            .w(panel_size.width)
                            .h(panel_size.height)
                            .child(
                                canvas(
                                    move |bounds, window, _| {
                                        if region
                                            .borrow_mut()
                                            .update(&[bounds], window.scale_factor())
                                        {
                                            crate::platform::input_region(window, &[bounds]);
                                        }
                                    },
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .size_full(),
                            )
                            .child(self.panel(window, cx)),
                    ),
            )
            .into_any_element()
    }
}
