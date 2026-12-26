use noether_guard::*;

#[test]
fn every_momentum_component_is_watched() {
    let mut m = ConservationMonitor::newtonian(0.01);
    let mut v = [10.0, 1.0, 2.0, 3.0, 0.5, 0.0, 0.0];
    m.tick(0.0, &v).unwrap();
    assert_eq!(m.total_violations(), 0, "a real system is not at zero");
    v[3] = 4.0;
    m.tick(1.0, &v).unwrap();
    assert_eq!(m.history[1].violations, vec![1]);
}

#[test]
fn gauge_without_generators_is_an_error() {
    let mut m = ConservationMonitor::new();
    m.add_law(ConservationLaw::new(
        Symmetry::Gauge(SymmetryGroup {
            name: "q".into(),
            generators: 0,
        }),
        0.0,
        0.1,
    ));
    assert!(m.tick(0.0, &[]).is_err());
}

#[test]
fn nothing_checked_is_not_healthy() {
    let m = ConservationMonitor::hamiltonian(0.01);
    let text = m.report().to_text();
    assert!(
        !text.contains("100.0%") && !text.contains("satisfied"),
        "{text}"
    );
    assert!(ConservationMonitor::new().tick(0.0, &[]).is_err());
}

#[test]
fn a_blown_up_value_is_a_violation_and_the_report_loads_again() {
    let mut m = ConservationMonitor::hamiltonian(0.01);
    m.tick(0.0, &[1.0]).unwrap();
    m.tick(1.0, &[f64::NAN]).unwrap();
    let r = m.report();
    assert_eq!(r.total_violations, 1);
    let back: Report = serde_json::from_str(&r.to_json()).unwrap();
    assert_eq!(back.total_ticks, 2);
    assert!(m.tick(f64::NAN, &[1.0]).is_err());
    assert!(ConservationMonitor::hamiltonian(f64::NAN)
        .tick(0.0, &[1.0])
        .is_err());
}
