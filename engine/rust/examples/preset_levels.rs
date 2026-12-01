//! Each preset sound alone, its RMS and peak through a busy scene (for balancing them).
use engine::bank::mixer::BankMixer;
use engine::bank::Bank;
use engine::body::GelBody;
use engine::feedback::signal as sig;

fn main() {
    for s in Bank::presets().sounds {
        let mut m = BankMixer::new(192);
        let mut one = s.clone();
        one.on = true;
        m.set_bank(Bank { sounds: vec![one] });
        let mut body = GelBody::new();
        body.configure(5.0, 300.0);
        body.rim_springs(800.0, 0.0, 0.0);
        let (mut e, mut pk, mut n) = (0f64, 0f32, 0usize);
        for k in 0..2500usize {
            let t = k as f32 * 0.004;
            if k % 250 == 10 {
                body.kick(1.0, 2.0, 0.0, 4.0, 4, true);
                m.event(1, 0.0, 2.0, 1.0);
                m.event(2, 80.0, 0.8, 0.0);
                m.event(3, 40.0, 0.9, 0.0);
            }
            if k % 13 == 0 {
                m.event(4, 0.0, 0.7, 0.0);
                m.event(5, 0.0, 0.6, 0.0);
            }
            body.advance_to(k as i64 * 4);
            let mut x = [0f32; sig::N];
            x[sig::AWAKE] = if body.awake() { 1.0 } else { 0.0 };
            x[sig::CORE] = body.swing();
            x[sig::CORE_VEL] = body.swing_vel();
            x[sig::RIM] = body.flat();
            x[sig::RIM_VEL] = body.flat_vel();
            x[sig::HZ] = body.rim_hz();
            x[sig::CORE_HZ] = body.hz();
            x[sig::SETTLE_MS] = body.settle_ms();
            x[sig::KICKS] = body.kicks() as f32;
            let w = 0.5 + 0.5 * (t * 0.8).sin();
            x[sig::ENERGY] = w;
            x[sig::FLOW] = w;
            x[sig::EDDIES] = w;
            x[sig::SHEAR] = w * w;
            m.follow(&x, 0.0);
            m.modes(&body.modes());
            m.render(1.0);
            for v in &m.out {
                e += (*v as f64).powi(2);
                pk = pk.max(v.abs());
                n += 1;
            }
        }
        println!(
            "{:10} rms {:7.4} peak {:.3}",
            s.id,
            (e / n as f64).sqrt(),
            pk
        );
    }
}
