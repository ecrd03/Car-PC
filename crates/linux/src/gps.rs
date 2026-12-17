use std::{
    io::{BufRead, BufReader, Write},
    net::TcpStream,
    time::Duration,
};
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fix {
    pub position: (f64, f64),
    pub mph: Option<u16>,
}
fn parse(line: &str) -> Option<Fix> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    if v["class"] != "TPV" || v["mode"].as_u64()? < 2 {
        return None;
    }
    let (lat, lon) = (v["lat"].as_f64()?, v["lon"].as_f64()?);
    (lat.abs() <= 90. && lon.abs() <= 180.).then_some(Fix {
        position: (lat, lon),
        mph: v["speed"]
            .as_f64()
            .filter(|s| *s >= 0.)
            .map(|s| (s * 2.236936).round() as u16),
    })
}
pub fn watch(mut send: impl FnMut(Option<Fix>) -> bool) {
    loop {
        if let Ok(mut stream) = TcpStream::connect("127.0.0.1:2947") {
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let _ = stream.write_all(b"?WATCH={\"enable\":true,\"json\":true};\n");
            for line in BufReader::new(stream).lines().map_while(Result::ok) {
                if line.contains("\"TPV\"") && !send(parse(&line)) {
                    return;
                }
            }
        }
        if !send(None) {
            return;
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}
#[test]
fn valid_fix_only() {
    assert_eq!(
        parse(r#"{"class":"TPV","mode":3,"lat":34,"lon":-118,"speed":10}"#)
            .unwrap()
            .mph,
        Some(22)
    );
    assert_eq!(
        parse(r#"{"class":"TPV","mode":2,"lat":34,"lon":-118}"#),
        Some(Fix {
            position: (34., -118.),
            mph: None
        })
    );
    assert_eq!(
        parse(r#"{"class":"TPV","mode":1,"lat":34,"lon":-118}"#),
        None
    );
}
