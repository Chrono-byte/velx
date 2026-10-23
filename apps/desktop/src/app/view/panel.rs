use super::*;
impl View {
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
        let region = self.panel_region.clone();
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
                                        let state = PanelRegion {
                                            bounds,
                                            scale: window.scale_factor(),
                                        };
                                        if region.get() != Some(state) {
                                            crate::platform::input_region(
                                                window,
                                                &[bounds],
                                            );
                                            region.set(Some(state));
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
