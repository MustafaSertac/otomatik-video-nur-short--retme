//! Zamanlama ölçümü: ilk videonun elle bulunan sınırlarıyla karşılaştırır (gerçek arşiv gerekir).
use studio::modules::{align, projects, steps};
fn main() {
    let known = [4.05, 7.5, 12.2, 15.45, 18.3, 21.1, 26.4, 30.4, 34.1, 39.9, 44.1, 47.6];
    let p = projects::get(3).unwrap();
    let quiet = align::silences(&studio::media::source(&p.recording_path).unwrap(), p.start, p.duration).unwrap();
    println!("{} duraklama: {:.1?}", quiet.len(), quiet);
    let tokens = steps::tokens(p.recording_id, p.start, p.end, &quiet).unwrap();
    let fold = studio::text::fold;
    let mut at = 0;
    let mut cuts = vec![];
    for s in &p.plan.scenes {
        if at > 0 { cuts.push(at); }
        at += s.text.split_whitespace().count();
    }
    println!("kelime {} / sahne kelimesi {at}; ilk {:?}", tokens.len(), tokens.iter().take(4).map(|t| fold(&t.text)).collect::<Vec<_>>());
    let list = steps::scenes(&tokens, &cuts, &[], p.duration, &quiet);
    let mut good = 0;
    for (s, k) in list[1..].iter().zip(known) {
        let raw = tokens[cuts[s.id - 2]].at;
        let far = s.start_sec - k;
        good += (far.abs() <= 0.3) as i32;
        println!("{:>2} elle {k:>5.2} bulunan {:>6.2} fark {far:>5.2} ham {raw:>6.2} {} {}", s.id, s.start_sec, if s.estimated { "tahmin" } else { "" }, s.text);
    }
    println!("±0,3 sn içinde {good}/{}", known.len());
}
