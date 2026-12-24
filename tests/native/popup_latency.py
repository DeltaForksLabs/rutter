"""Non-gating client-request to first visible popup ink benchmark on owned FRAYM.

The observation is X11 readback of the nested compositor window. It is not
wp_presentation, wall-to-glass latency, or a timestamp for EGL buffer submission.
See POPUP_LATENCY.md for how to build comparable instrumented examples.
"""

import argparse
from collections.abc import Iterable
from dataclasses import asdict, dataclass
import json
import math
import os
from pathlib import Path
import re
import shutil
from statistics import median
import subprocess
import sys
import tempfile
import time

from layer_shell_smoke import stop, wait_for
from minimized_surface_smoke import owned_fraym_session, supervise
from native_popup_smoke import HEIGHT, POPUP_HEIGHTS, WIDTH


OPEN_MARKER = re.compile(r"^RUTTER_POPUP_OPEN_NS (\d+)$", re.M)
POPUP_ROLE = re.compile(r"get_popup\(new id xdg_popup[#@](\d+), nil,")
BACKEND_MARKER = re.compile(r"^rutter: initialized (\w+) backend$", re.M)
LAYER_SURFACE = re.compile(r"get_layer_surface\(new id zwlr_layer_surface_v1[#@]\d+, "
                           r"wl_surface[#@](\d+),")
POLL_SECONDS = 0.002
CLOCK_DRIFT_NS = 2_000_000


@dataclass(frozen=True)
class ConfiguredPopup:
    request_ns: int
    role_id: int
    x: int
    y: int
    width: int
    height: int

    def sample_rect(self) -> tuple[int, int, int, int]:
        # The unchanged example's UTC clock spans this strip. A clear-only
        # buffer should never count as ink.
        return self.x + 12, self.y + 14, 180, 22


@dataclass(frozen=True)
class Observation:
    lower_ms: float
    upper_ms: float


def configured_popup(trace: str) -> ConfiguredPopup | None:
    requests = OPEN_MARKER.findall(trace)
    roles = POPUP_ROLE.findall(trace)
    if len(requests) > 1 or len(roles) > 1:
        raise RuntimeError("expected one surface-open request and one native popup per click")
    if not requests or not roles:
        return None
    role = int(roles[0])
    popup = rf"xdg_popup[#@]{role}"
    if (not re.search(rf"zwlr_layer_surface_v1[#@]\d+\.get_popup\({popup}\)", trace)
            or not re.search(rf"{popup}\.grab\(", trace)):
        return None
    configure = re.search(rf"{popup}\.configure\((-?\d+), (-?\d+), (\d+), (\d+)\)", trace)
    if not configure:
        return None
    result = ConfiguredPopup(int(requests[0]), role, *map(int, configure.groups()))
    x, y, width, height = result.x, result.y, result.width, result.height
    if (width != 384 or height not in (448, 560, *POPUP_HEIGHTS) or x < 0 or y < 32
            or x + width > WIDTH or y + height > HEIGHT):
        raise RuntimeError(f"unexpected native popup geometry: {result}")
    return result


def clock_ink(pixels: list[int]) -> bool:
    return len(set(pixels)) >= 4


def epoch_offset_ns() -> int:
    return time.time_ns() - time.monotonic_ns()


def observation(request: int, absent_start: int | None, present_end: int) -> Observation:
    if not 0 < request <= present_end:
        raise RuntimeError("request and pixel timestamps are not in the same epoch")
    if absent_start is not None and absent_start > present_end:
        raise RuntimeError("last empty sample follows the visible sample")
    lower = max(request, absent_start if absent_start is not None else request)
    return Observation((lower - request) / 1e6, (present_end - request) / 1e6)


def first_visible(host, fixture, read_cycle, deadline):
    popup, empty_start = None, None
    while time.monotonic() < deadline:
        if fixture.poll() is not None:
            raise RuntimeError(f"example exited {fixture.returncode} before the popup painted")
        popup = popup or configured_popup(read_cycle())
        if popup is not None:
            started = time.time_ns()
            pixels = host.sample(*popup.sample_rect())
            finished = time.time_ns()
            if clock_ink(pixels):
                return popup, observation(popup.request_ns, empty_start, finished)
            empty_start = started
        time.sleep(POLL_SECONDS)
    raise RuntimeError("native popup did not configure, grab, and paint clock ink")


def open_and_close(host, fixture, read_trace):
    host.move(16, 16)
    trace_start = len(read_trace())

    def read_cycle():
        return read_trace()[trace_start:]

    offset = epoch_offset_ns()
    host.button(True)
    try:
        popup, measured = first_visible(host, fixture, read_cycle, time.monotonic() + 8)
    finally:
        host.button(False)
    if abs(epoch_offset_ns() - offset) > CLOCK_DRIFT_NS:
        raise RuntimeError("realtime clock shifted during a popup sample; rerun the benchmark")

    # Retire the real grab via a native outside click. Keep the same parent
    # alive, but never retain a popup or viewport across measured opens.
    host.move(WIDTH - 20, HEIGHT - 20)
    host.button(True)
    host.button(False)
    retired = rf"xdg_popup[#@]{popup.role_id}\.destroy\(\)"
    wait_for(lambda: re.search(retired, read_cycle()), "native popup retires", timeout=6)
    wait_for(lambda: not clock_ink(host.sample(*popup.sample_rect())), "retired popup pixels disappear", timeout=4)
    return measured


def build_summary(values: Iterable[float]) -> dict[str, int | float]:
    ordered = sorted(values)
    p95 = ordered[math.ceil(len(ordered) * 0.95) - 1]
    return {"samples": len(ordered), "min": ordered[0], "median": median(ordered),
            "p95": p95, "max": ordered[-1]}


def pair_order(process: int) -> tuple[str, str]:
    return ("before", "after") if process % 2 == 0 else ("after", "before")


def opengl_panel_ready(trace: str) -> bool:
    backends = BACKEND_MARKER.findall(trace)
    if any(backend != "opengl" for backend in backends):
        raise RuntimeError("comparison requires OpenGL; the example selected a different backend")
    # A failed renderer probe may create its own layer role. Match a real
    # buffer on one of the parent's native surfaces, not just any attachment.
    return bool(backends and any(
        re.search(rf"wl_surface[#@]{surface}\.attach\(wl_buffer[#@]", trace)
        for surface in LAYER_SURFACE.findall(trace)
    ))


def measure_process(host, fixture, read_trace, opens):
    def panel_ready():
        if fixture.poll() is not None:
            raise RuntimeError(f"example exited {fixture.returncode} before panel readiness")
        return opengl_panel_ready(read_trace())

    wait_for(panel_ready, "OpenGL panel submits a native buffer", timeout=20)
    initial_layer_roles = read_trace().count("get_layer_surface(")
    observations = [open_and_close(host, fixture, read_trace) for _ in range(opens)]
    trace = read_trace()
    if (trace.count("get_layer_surface(") != initial_layer_roles
            or len(POPUP_ROLE.findall(trace)) != opens
            or BACKEND_MARKER.findall(trace) != ["opengl"] * (opens + 1)
            or "error in client communication" in trace.lower()):
        raise RuntimeError("expected one OpenGL parent and one OpenGL native popup per click")
    return observations


def advertised_presentation(env, root):
    executable = shutil.which("wayland-info")
    if executable is None:
        return None
    with (root / "globals.log").open("w") as log:
        subprocess.run([executable], env=env, stdout=log, check=True, timeout=6)
    return "wp_presentation" in (root / "globals.log").read_text(errors="replace")


def worker(args, root):
    programs = {"before": args.before.resolve(), "after": args.after.resolve()}
    samples = {label: [] for label in programs}
    with owned_fraym_session(root, args.fraym, args.xvfb) as (host, env, launch):
        feedback_available = advertised_presentation(env, root)
        invalid_icd = root / "no-vulkan-icd.json"
        invalid_icd.write_text("{}")
        client_env = dict(env, WAYLAND_DEBUG="client", RUTTER_POPUP_LATENCY="1",
                          VK_DRIVER_FILES=str(invalid_icd), VK_ICD_FILENAMES=str(invalid_icd))
        for index in range(args.processes):
            for label in pair_order(index):
                log_name = f"{label}-{index + 1}"
                fixture = launch(log_name, [programs[label], "top"], client_env)
                log = root / f"{log_name}.log"
                try:
                    observed = measure_process(host, fixture, lambda: log.read_text(errors="replace"), args.opens)
                    samples[label].append([asdict(sample) for sample in observed])
                    print(f"{log_name}: first {observed[0].upper_ms:.3f} ms, "
                          f"reopen median {median(x.upper_ms for x in observed[1:]):.3f} ms", flush=True)
                finally:
                    stop(fixture)
        (root / "samples.json").write_text(json.dumps({
            "backend": "software opengl",
            "endpoint": "clock ink observed in nested X11 window",
            "wp_presentation_advertised": feedback_available,
            "samples_ms": samples,
        }, indent=2))
        for label, runs in samples.items():
            first = build_summary([run[0]["upper_ms"] for run in runs])
            warm = [sample for run in runs for sample in run[1:]]
            upper = build_summary([sample["upper_ms"] for sample in warm])
            uncertainty = median(sample["upper_ms"] - sample["lower_ms"] for sample in warm)
            print(f"{label} first-open upper bounds (ms): {first}", flush=True)
            print(f"{label} reopen upper bounds (ms): {upper}; median interval {uncertainty:.3f} ms", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("fraym", "xvfb", "before", "after"):
        parser.add_argument(f"--{name}", required=True, type=Path)
    parser.add_argument("--processes", default=3, type=int, help="fresh processes per revision")
    parser.add_argument("--opens", default=9, type=int, help="opens per process, including the first")
    parser.add_argument("--keep", action="store_true")
    parser.add_argument("--worker", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args()
    if not 1 <= args.processes <= 8 or not 2 <= args.opens <= 16:
        parser.error("expected 1–8 process pairs and 2–16 opens per process")
    for binary in (args.fraym, args.xvfb, args.before, args.after):
        if not binary.is_file() or not os.access(binary, os.X_OK):
            parser.error(f"expected executable file: {binary}")
    if args.worker:
        worker(args, args.worker)
        return
    root = Path(tempfile.mkdtemp(prefix="rutter-popup-latency-", dir="/tmp/opencode"))
    success = False
    try:
        command = [sys.executable, "-u", str(Path(__file__).resolve()), *sys.argv[1:],
                   "--worker", str(root)]
        status = supervise(command, 300)
        if status:
            raise RuntimeError(f"popup latency worker exited {status}")
        success = True
    finally:
        if success and not args.keep:
            shutil.rmtree(root)
        else:
            print(f"Artifacts: {root}", flush=True)


if __name__ == "__main__":
    main()
