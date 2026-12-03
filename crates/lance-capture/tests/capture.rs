mod common;

use common::{run, serial};
use lance_capture::{Capture, CaptureEvent, CaptureSettings, listMonitors};
use lance_ipc::CaptureMethod;

fn settings(monitorId: &str, method: CaptureMethod, fps: u32, outputHeight: u32) -> CaptureSettings {
    CaptureSettings { monitorId: monitorId.into(), method, fps, outputHeight, captureCursor: false }
}

fn checkRun(label: &str, settings: &CaptureSettings, seconds: f64, snapshotAt: &[u64]) {
    let report = common::runWithGpu(label, settings, seconds, snapshotAt).unwrap();
    report.print(label);
    for (i, snap) in report.snapshots.iter().enumerate() {
        let path = snap.savePng(&format!("{label}_{i}.png"), 2).unwrap();
        println!("[{label}] snapshot {i}: {}x{} mean luma {:.1} stddev {:.1} -> {}", snap.width, snap.height, snap.meanLuma(), snap.lumaStdDev(), path.display());
        assert!(snap.lumaStdDev() > 3.0, "snapshot {i} looks uniform/black");
    }
    assert_eq!(report.stats.framesOut, report.ticks);
    assert_eq!(report.stats.newFrames + report.stats.repeatedFrames, report.stats.framesOut);
    assert!(report.stats.newFrames >= 1);
    if report.stats.lateTicks == 0 {
        assert_eq!(report.spacingOutliers, 0, "pts spacing outside 166667 +- 5000 hns");
    }
}

#[test]
fn listMonitorsFindsDisplays() {
    let _guard = serial.lock();
    let monitors = listMonitors().unwrap();
    for m in &monitors {
        println!("{}", monitorLine(m));
    }
    assert!(!monitors.is_empty());
    assert_eq!(monitors.iter().filter(|m| m.primary).count(), 1);
    assert!(monitors.iter().all(|m| m.width > 0 && m.height > 0 && m.id.starts_with(r"\\.\DISPLAY")));
}

fn monitorLine(m: &lance_ipc::MonitorInfo) -> String {
    format!("{:?}", m)
}

#[test]
#[ignore]
fn duplicationDisplay1At60Fps10s() {
    let _guard = serial.lock();
    checkRun("dda_display1_60", &settings(r"\\.\DISPLAY1", CaptureMethod::Duplication, 60, 0), 10.0, &[30, 300, 590]);
}

#[test]
#[ignore]
fn wgcDisplay1At60Fps10s() {
    let _guard = serial.lock();
    checkRun("wgc_display1_60", &settings(r"\\.\DISPLAY1", CaptureMethod::Wgc, 60, 0), 10.0, &[30, 300, 590]);
}

#[test]
#[ignore]
fn duplicationDisplay3() {
    let _guard = serial.lock();
    checkRun("dda_display3_60", &settings(r"\\.\DISPLAY3", CaptureMethod::Duplication, 60, 0), 5.0, &[30, 290]);
}

#[test]
#[ignore]
fn autoDownscaled1080p() {
    let _guard = serial.lock();
    let s = settings(r"\\.\DISPLAY1", CaptureMethod::Auto, 60, 1080);
    let report = run(&s, 5.0, &[30, 290]).unwrap();
    report.print("auto_display1_1080p");
    assert_eq!(report.size, (1920, 1080));
    for (i, snap) in report.snapshots.iter().enumerate() {
        assert_eq!((snap.width, snap.height), (1920, 1080));
        let path = snap.savePng(&format!("auto_display1_1080p_{i}.png"), 1).unwrap();
        println!("[auto_display1_1080p] snapshot {i}: mean luma {:.1} stddev {:.1} -> {}", snap.meanLuma(), snap.lumaStdDev(), path.display());
        assert!(snap.lumaStdDev() > 3.0);
    }
}

#[test]
#[ignore]
fn wgcDownscaled1080p() {
    let _guard = serial.lock();
    let s = settings(r"\\.\DISPLAY1", CaptureMethod::Wgc, 60, 1080);
    let report = run(&s, 3.0, &[30]).unwrap();
    report.print("wgc_display1_1080p");
    assert_eq!(report.size, (1920, 1080));
    for snap in &report.snapshots {
        assert!(snap.lumaStdDev() > 3.0);
    }
}

#[test]
#[ignore]
fn duplicationRecoversFromAccessLost() {
    let _guard = serial.lock();
    let mut capture = Capture::new(&settings(r"\\.\DISPLAY1", CaptureMethod::Duplication, 60, 0)).unwrap();
    let mut frames = Vec::new();
    for i in 0..240 {
        if i == 60 || i == 150 {
            capture.debugSimulateAccessLost().unwrap();
        }
        match capture.next().unwrap() {
            CaptureEvent::Frame(f) => frames.push((f.ptsHns, f.isRepeat, f.poolIndex)),
            CaptureEvent::FormatChanged { width, height } => panic!("unexpected format change {width}x{height}"),
        }
    }
    let stats = capture.stats();
    let spacing: Vec<i64> = frames.windows(2).map(|w| w[1].0 - w[0].0).collect();
    let repeatsAfterLoss = frames[60..75].iter().filter(|f| f.1).count();
    let newAfterRecovery = frames[170..].iter().filter(|f| !f.1).count();
    println!("[recovery] {stats:?} repeats in 15 ticks after loss: {repeatsAfterLoss}, new frames after second recovery: {newAfterRecovery}, spacing min/max {}/{}", spacing.iter().min().unwrap(), spacing.iter().max().unwrap());
    assert_eq!(stats.recoveries, 2);
    assert_eq!(stats.framesOut, 240);
    assert!(repeatsAfterLoss >= 5);
    assert!(newAfterRecovery > 0);
    assert!(spacing.iter().all(|&d| (166_666..=166_667).contains(&d)) || stats.lateTicks > 0);
}

#[test]
#[ignore]
fn duplicationDisplay2KeepsDesktopOrientation() {
    let _guard = serial.lock();
    let monitor = listMonitors().unwrap().into_iter().find(|m| m.id.eq_ignore_ascii_case(r"\\.\DISPLAY2")).expect("DISPLAY2");
    let expected = ((monitor.width & !1).max(2), (monitor.height & !1).max(2));
    let mut capture = Capture::new(&settings(&monitor.id, CaptureMethod::Duplication, 60, 0)).unwrap();
    assert_eq!(capture.outputSize(), expected, "{}", capture.methodName());
    for _ in 0..60 {
        if let CaptureEvent::FormatChanged { width, height } = capture.next().unwrap() {
            panic!("unexpected format change {width}x{height}");
        }
    }
    assert_eq!(capture.outputSize(), expected);
    assert!(capture.stats().newFrames >= 1);
    println!("[dda orientation] {}: {}x{} via {}", monitor.id, expected.0, expected.1, capture.methodName());
}

#[test]
#[ignore]
fn autoPrefersBorderlessWgc() {
    let _guard = serial.lock();
    for monitor in [r"\\.\DISPLAY2", r"\\.\DISPLAY3"] {
        let capture = Capture::new(&settings(monitor, CaptureMethod::Auto, 60, 0)).unwrap();
        let method = capture.methodName();
        println!("[auto] {monitor}: {method} border {:?}", capture.wgcBorder());
        assert!(method.starts_with("Windows Graphics Capture"), "{method}");
        assert!(method.contains("1 buffer"), "{method}");
        assert_eq!(capture.wgcBorder().map(|b| (b.0, b.1)), Some(("Allowed".to_string(), Some(false))));
    }
}

#[test]
#[ignore]
fn autoDisplay3At60Fps10s() {
    let _guard = serial.lock();
    checkRun("auto_display3_60", &settings(r"\\.\DISPLAY3", CaptureMethod::Auto, 60, 0), 10.0, &[30, 590]);
}

#[test]
#[ignore]
fn autoDisplay2At60Fps10s() {
    let _guard = serial.lock();
    checkRun("auto_display2_60", &settings(r"\\.\DISPLAY2", CaptureMethod::Auto, 60, 0), 10.0, &[30, 590]);
}

#[test]
#[ignore]
fn wgcRecoversFromClosedItem() {
    let _guard = serial.lock();
    let mut capture = Capture::new(&settings(r"\\.\DISPLAY2", CaptureMethod::Wgc, 60, 0)).unwrap();
    let mut frames = Vec::new();
    for i in 0..240 {
        if i == 60 || i == 150 {
            capture.debugSimulateAccessLost().unwrap();
        }
        match capture.next().unwrap() {
            CaptureEvent::Frame(f) => frames.push((f.ptsHns, f.isRepeat)),
            CaptureEvent::FormatChanged { width, height } => panic!("unexpected format change {width}x{height}"),
        }
    }
    let stats = capture.stats();
    let spacing: Vec<i64> = frames.windows(2).map(|w| w[1].0 - w[0].0).collect();
    let newAfter = frames[160..].iter().filter(|f| !f.1).count();
    println!("[wgc recovery] {stats:?} new frames after second recovery: {newAfter}, spacing min/max {}/{}, method {}", spacing.iter().min().unwrap(), spacing.iter().max().unwrap(), capture.methodName());
    assert_eq!(stats.recoveries, 2);
    assert_eq!(stats.framesOut, 240);
    assert!(spacing.iter().all(|&d| (166_666..=166_667).contains(&d)) || stats.lateTicks > 0);
}
