"""Deterministic checks for the native popup latency observer; no displays."""

import unittest

import popup_latency as bench


CONFIGURED = (
    "RUTTER_POPUP_OPEN_NS 1000000000\n"
    "xdg_surface@6.get_popup(new id xdg_popup@14, nil, xdg_positioner@9)\n"
    "zwlr_layer_surface_v1@3.get_popup(xdg_popup@14)\n"
    "xdg_popup@14.grab(wl_seat@8, 2)\n"
    "xdg_popup#14.configure(0, 36, 384, 448)\n"
)


class PopupLatencyTests(unittest.TestCase):
    def test_requires_matching_native_role_grab_and_geometry(self):
        popup = bench.configured_popup(CONFIGURED)
        self.assertEqual(popup.role_id, 14)
        self.assertEqual(popup.request_ns, 1_000_000_000)
        self.assertEqual(popup.sample_rect(), (12, 50, 180, 22))
        for missing in ("RUTTER_POPUP_OPEN_NS", "xdg_surface@6.get_popup",
                        "zwlr_layer_surface_v1@3.get_popup", "xdg_popup@14.grab"):
            trace = "\n".join(line for line in CONFIGURED.splitlines() if not line.startswith(missing))
            self.assertIsNone(bench.configured_popup(trace))
        self.assertIsNone(bench.configured_popup(CONFIGURED.replace("popup#14.configure", "popup#15.configure")))

    def test_rejects_duplicate_opens_and_outside_geometry(self):
        with self.assertRaisesRegex(RuntimeError, "one surface-open request"):
            bench.configured_popup(CONFIGURED + CONFIGURED)
        with self.assertRaisesRegex(RuntimeError, "unexpected native popup geometry"):
            bench.configured_popup(CONFIGURED.replace("0, 36, 384, 448", "1400, 36, 384, 448"))

    def test_accepts_the_taller_world_clock_example(self):
        for height in (560, *bench.POPUP_HEIGHTS):
            popup = bench.configured_popup(CONFIGURED.replace("384, 448", f"384, {height}"))
            self.assertEqual(popup.height, height)
            self.assertEqual(popup.sample_rect(), (12, 50, 180, 22))

    def test_clear_buffer_is_not_visible_ink(self):
        self.assertFalse(bench.clock_ink([100] * 50))
        self.assertTrue(bench.clock_ink([0, 10, 50, 100] * 25))

    def test_requires_a_buffer_on_the_opengl_layer_parent(self):
        panel = (
            "zwlr_layer_shell_v1@1.get_layer_surface(new id zwlr_layer_surface_v1@3, wl_surface@4, nil, 2, \"clock\")\n"
            "rutter: initialized opengl backend\n"
        )
        self.assertFalse(bench.opengl_panel_ready(panel + "wl_surface@4.attach(nil, 0, 0)\n"))
        self.assertFalse(bench.opengl_panel_ready(panel + "wl_surface@5.attach(wl_buffer@6, 0, 0)\n"))
        self.assertTrue(bench.opengl_panel_ready(panel + "wl_surface@4.attach(wl_buffer@6, 0, 0)\n"))
        with self.assertRaisesRegex(RuntimeError, "requires OpenGL"):
            bench.opengl_panel_ready(panel.replace("opengl", "cpu"))

    def test_reports_observation_interval_not_a_presentation_timestamp(self):
        ns = 1_000_000_000
        self.assertEqual(bench.observation(ns, ns + 4_000_000, ns + 8_000_000), bench.Observation(4.0, 8.0))
        self.assertEqual(bench.observation(ns, None, ns + 8_000_000), bench.Observation(0.0, 8.0))
        self.assertEqual(bench.observation(ns, ns - 1, ns + 8_000_000), bench.Observation(0.0, 8.0))
        with self.assertRaisesRegex(RuntimeError, "same epoch"):
            bench.observation(ns, None, ns - 1)
        with self.assertRaisesRegex(RuntimeError, "last empty sample"):
            bench.observation(ns, ns + 4, ns + 3)

    def test_nearest_rank_stats_and_alternating_process_order(self):
        self.assertEqual(
            bench.build_summary(range(1, 21)),
            {"samples": 20, "min": 1, "median": 10.5, "p95": 19, "max": 20},
        )
        self.assertEqual([bench.pair_order(i) for i in range(3)],
                         [("before", "after"), ("after", "before"), ("before", "after")])


if __name__ == "__main__":
    unittest.main()
