//! `pick_explained`: the outcome with the rows that are the caller's place, the reasons and notes a
//! picker needs, and what a read may take. Addresses are made up.
use placematch::{Explained, Matcher, Outcome, Pick, PickOptions, Row, Rules, Verdict};

fn explain(m: &Matcher, query: &str, rows: &[&str]) -> Explained {
    let rows: Vec<Row> = rows.iter().map(|&t| Row::from(t)).collect();
    m.pick_explained(query, &rows, &PickOptions { country: Some("US") })
}

#[test]
fn a_match_lists_every_row_of_the_place_in_site_order() {
    let m = Matcher::new();
    let rows = ["Example Hotel, 10 Example St, Springfield, IL 62701", "12 Example St, Springfield, IL 62701", "10 Example Street, Springfield, IL 62701"];
    let e = explain(&m, "10 Example St, Springfield, IL 62701", &rows);
    assert_eq!(e.outcome, Outcome::Match);
    // the plain listing is PlaceMatch's own choice; the business listing at the address is the same place
    assert_eq!(e.index, Some(2));
    assert_eq!(e.same, vec![0, 2]);
    assert!(e.reasons.is_empty() && e.notes.is_empty() && !e.cross_script && e.prefer_on_read.is_none());
    assert_eq!(e.rows[1].verdict, Verdict::Different);
    assert!(e.rows[1].reasons.contains(&"house_number"));
    assert_eq!(e.rows[0].verdict, Verdict::Same);
}

#[test]
fn a_listing_that_leaves_out_the_callers_unit_is_a_match_with_a_note() {
    let m = Matcher::new();
    let e = explain(&m, "10 Example St, Apt 4, Springfield, IL", &["10 Example St, Springfield, IL 62701"]);
    assert_eq!((e.outcome, e.index, e.notes.clone()), (Outcome::Match, Some(0), vec!["unit_not_listed"]));
    // a listing that keeps the unit is taken, with no note
    let e = explain(&m, "10 Example St, Apt 4, Springfield, IL", &["10 Example St, Springfield, IL 62701", "10 Example St, Apt 4, Springfield, IL 62701"]);
    assert_eq!((e.outcome, e.index, e.notes.len()), (Outcome::Match, Some(1), 0));
}

#[test]
fn a_unit_the_caller_did_not_give_asks() {
    let m = Matcher::new();
    let e = explain(&m, "10 Example St, Springfield", &["10 Example St, Apt 4, Springfield", "11 Example St, Springfield"]);
    assert_eq!((e.outcome, e.same.clone(), e.reasons.clone()), (Outcome::Ambiguous, vec![0], vec!["unit_not_given"]));
}

#[test]
fn another_postcode_at_the_same_number_and_street_asks() {
    let m = Matcher::new();
    let q = "10 Example St, Springfield, IL 62701";
    let e = explain(&m, q, &["10 Example St, Springfield, IL 62702", "11 Example St, Springfield, IL 62701"]);
    assert_eq!((e.outcome, e.same.clone(), e.reasons.clone()), (Outcome::Ambiguous, vec![0], vec!["postcode_differs"]));
    // `pick` still answers whether a row is the place: none of them is
    assert_eq!(m.pick(q, &["10 Example St, Springfield, IL 62702"], Some("US")), Pick::None);
    // the right postcode among them is the match
    let e = explain(&m, q, &["10 Example St, Springfield, IL 62702", "10 Example St, Springfield, IL 62701"]);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(1)));
}

#[test]
fn a_listing_of_the_street_without_the_callers_number_asks() {
    let m = Matcher::new();
    let e = explain(&m, "10 Example Square, Springfield", &["Example Square, Springfield"]);
    assert_eq!((e.outcome, e.same.clone(), e.reasons.clone()), (Outcome::Ambiguous, vec![0], vec!["number_not_listed"]));
    // a town alone is not the street
    assert_eq!(explain(&m, "10 Example Square, Springfield", &["Springfield, IL"]).outcome, Outcome::None);
}

fn explain_in(m: &Matcher, country: Option<&str>, query: &str, rows: &[&str]) -> Explained {
    let rows: Vec<Row> = rows.iter().map(|&t| Row::from(t)).collect();
    m.pick_explained(query, &rows, &PickOptions { country })
}

#[test]
fn a_house_number_range_holding_the_number_matches_under_the_same_postcode() {
    let m = Matcher::new();
    let q = "12 Example St, Springfield, IL 62701";
    let e = explain(&m, q, &["10-14 Example St, Springfield, IL 62701"]);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(0)));
    assert!(e.rows[0].reasons.contains(&"house_number_range"));
    // another postcode asks, as for a single number
    assert_eq!(explain(&m, q, &["10-14 Example St, Springfield, IL 62702"]).reasons, vec!["postcode_differs"]);
    // no postcode on both sides to confirm the range: ask
    let e = explain(&m, "12 Example St, Springfield", &["10-14 Example St, Springfield"]);
    assert_eq!((e.outcome, e.same.clone(), e.reasons.clone()), (Outcome::Ambiguous, vec![0], vec!["number_range"]));
    assert_eq!(explain(&m, q, &["10-14 Example St, Springfield"]).reasons, vec!["number_range"]);
    // a range listing and the number itself are one place; the number's own row is taken
    let e = explain(&m, q, &["10-14 Example St, Springfield, IL 62701", "12 Example St, Springfield, IL 62701"]);
    assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(1), vec![0, 1]));
}

/// Two different listed ranges that both hold the caller's number contradict each other: ask.
/// Identical ranges are one place.
#[test]
fn two_different_ranges_holding_the_number_ask() {
    let m = Matcher::new();
    let q = "12 Example St, Springfield, IL 62701";
    let e = explain(&m, q, &["10-14 Example St, Springfield, IL 62701", "12-16 Example St, Springfield, IL 62701"]);
    assert_eq!((e.outcome, e.same.clone(), e.reasons.clone()), (Outcome::Ambiguous, vec![0, 1], vec!["several_places"]));
    let e = explain(&m, q, &["Example Hotel, 10-14 Example St, Springfield, IL 62701", "10-14 Example St, Springfield, IL 62701"]);
    assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(1), vec![0, 1]));
}

/// A hyphenated pair is read as a range only where it means one, so a range never makes another
/// building the caller's: outside that, the pair is an ordinary house number.
#[test]
fn a_hyphenated_number_is_a_range_only_where_it_means_one() {
    let m = Matcher::new();
    let none = |country: Option<&str>, q: &str, row: &str| {
        let e = explain_in(&m, country, q, &[row]);
        assert_eq!((e.outcome, e.index), (Outcome::None, None), "{:?} {} / {}", country, q, row);
    };
    // Australia and New Zealand write a unit and its number "3-10" (unit 3 at number 10)
    none(Some("AU"), "5 Example St, Exampleton NSW 2000", "3-10 Example St, Exampleton NSW 2000");
    none(Some("AU"), "6 Example St, Exampleton NSW 2000", "4-8 Example St, Exampleton NSW 2000");
    none(Some("NZ"), "6 Example Road, Exampleton 1010", "4-8 Example Road, Exampleton 1010");
    // Hawaii writes a zone and a house number ("91-1234"); Queens a block and a lot ("12-34")
    none(Some("US"), "500 Example St, Kapolei, HI 96707", "498-502 Example St, Kapolei, HI 96707");
    none(Some("US"), "500 Example St, Kapolei, HI 96707", "91-1234 Example St, Kapolei, HI 96707");
    none(Some("US"), "20 Example St, Queens, NY 11105", "18-22 Example St, Queens, NY 11105");
    none(Some("US"), "20 Example St, Queens, NY 11105", "12-34 Example St, Queens, NY 11105");
    // no country to say what the hyphen means, given or shown by the texts
    none(None, "12 Example St, Springfield", "10-14 Example St, Springfield");
    none(None, "5 Asahimachi, Kurume", "3-10 Asahimachi, Kurume");
    // both sides of the street, too wide to be one building, not holding it, another street
    none(Some("US"), "12 Example St, Springfield, IL 62701", "10-15 Example St, Springfield, IL 62701");
    none(Some("US"), "11 Example St, Springfield, IL 62701", "10-14 Example St, Springfield, IL 62701");
    none(Some("US"), "150 Example St, Springfield, IL 62701", "100-198 Example St, Springfield, IL 62701");
    none(Some("US"), "20 Example St, Springfield, IL 62701", "10-30 Example St, Springfield, IL 62701");
    none(Some("US"), "12 Example St, Springfield, IL 62701", "16-20 Example St, Springfield, IL 62701");
    none(Some("US"), "12 Example St, Springfield, IL 62701", "10-14 Sample St, Springfield, IL 62701");
    // and none of these is even asked about as a range
    let e = explain_in(&m, Some("AU"), "5 Example St, Exampleton", &["3-10 Example St, Exampleton"]);
    assert_eq!(e.outcome, Outcome::None);
}

/// `pick` and `compare` keep their answers: they never read a range.
#[test]
fn pick_and_compare_never_read_a_range() {
    let m = Matcher::new();
    let (q, row) = ("12 Example St, Springfield, IL 62701", "10-14 Example St, Springfield, IL 62701");
    assert_eq!(m.pick(q, &[row], Some("US")), Pick::None);
    assert_eq!(m.compare(q, row, Some("US")), (Verdict::Different, vec!["house_number"]));
}

#[test]
fn the_same_number_and_street_in_two_towns_asks() {
    let m = Matcher::new();
    let e = explain(&m, "10 Example St", &["10 Example St, Springfield", "10 Example St, Shelbyville"]);
    assert_eq!((e.outcome, e.same.clone(), e.reasons.clone()), (Outcome::Ambiguous, vec![0, 1], vec!["several_places"]));
}

#[test]
fn a_pick_read_across_scripts_says_so() {
    let m = Matcher::new();
    let o = PickOptions { country: Some("RU") };
    let e = m.pick_explained("Улица Пример 10, Москва", &[Row::from("Ulitsa Primer 12, Moskva"), Row::from("Ulitsa Primer 10, Moskva")], &o);
    assert_eq!((e.outcome, e.index, e.cross_script), (Outcome::Match, Some(1), true));
    let e = m.pick_explained("Улица Пример 10, Москва", &[Row::from("Улица Пример 10, Москва")], &o);
    assert_eq!((e.outcome, e.cross_script), (Outcome::Match, false));
    let o = PickOptions { country: Some("JP") };
    let e = m.pick_explained("12 Asahicho, Kurume-shi", &[Row::from("久留米市旭町12")], &o);
    assert_eq!((e.outcome, e.cross_script), (Outcome::Match, true));
}

const PIN: &str = "Example Center, Exampleton, NY, USA";
const PIN_ELSEWHERE: &str = "Example Center, Othertown, NY, USA";
const VENUE: &str = "Jane Q. Example Convention Center, 429 Sample Ave, Exampleton, NY 10001, USA";

#[test]
fn a_same_name_pin_beside_a_categorized_venue_asks_and_a_read_may_take_the_venue() {
    let m = Matcher::new();
    let o = PickOptions { country: Some("US") };
    let q = "example center, exampleton, ny";
    let e = m.pick_explained(q, &[Row::from(PIN), Row { text: VENUE, categorized: true }], &o);
    assert_eq!((e.outcome, e.same.clone(), e.reasons.clone()), (Outcome::Ambiguous, vec![0, 1], vec!["place_name_variant"]));
    assert_eq!(e.prefer_on_read, Some(1));
    // the categorized one is preferred whichever it is
    let e = m.pick_explained(q, &[Row { text: PIN, categorized: true }, Row::from(VENUE)], &o);
    assert_eq!(e.prefer_on_read, Some(0));
    // only when the caller gave a town or postcode: for the name typed alone, a read may take the
    // pin, the one row of that very name
    let e = m.pick_explained("example center", &[Row::from(PIN), Row { text: VENUE, categorized: true }], &o);
    assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, Some(0)));
    // both or neither categorized: nothing to prefer
    for (a, b) in [(false, false), (true, true)] {
        let e = m.pick_explained(q, &[Row { text: PIN, categorized: a }, Row { text: VENUE, categorized: b }], &o);
        assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, None));
    }
    // two towns, or a row with no town of its own: the rows may be two places, so the venue is not
    // preferred (the name typed alone still has its one row of that very name)
    let e = m.pick_explained("example center", &[Row::from(PIN_ELSEWHERE), Row { text: VENUE, categorized: true }], &o);
    assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, Some(0)));
    let e = m.pick_explained("example center, exampleton, ny", &[Row::from("Example Center, NY, USA"), Row { text: VENUE, categorized: true }], &o);
    assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, None));
    // a category never turns a match into anything else
    let e = m.pick_explained("Example Park, Exampleton, CA", &[Row::from("Example Park, Exampleton, CA"), Row { text: "Example Park Ferry Terminal, Exampleton, CA", categorized: true }], &o);
    assert_eq!((e.outcome, e.index, e.prefer_on_read), (Outcome::Match, Some(0), None));
}

/// A read may take a longer-name row only when its name ends with the caller's name ("Jane Q.
/// Example Convention Center" for "Example Center"): one that goes on after it ("The Example Park
/// Hotel", "Jane Q. Example Park Suites") may be another place named after the caller's, so it is
/// asked about and never preferred.
#[test]
fn a_read_prefers_a_longer_name_only_when_it_ends_with_the_callers_name() {
    let m = Matcher::new();
    let o = PickOptions { country: Some("US") };
    let hotel = Row { text: "The Example Park Hotel, 5 Sample Rd, Springfield, IL", categorized: true };
    let e = m.pick_explained("example park, springfield, il", &[Row::from("Example Park, Springfield, IL, USA"), hotel], &o);
    assert_eq!((e.outcome, e.same.clone(), e.prefer_on_read), (Outcome::Ambiguous, vec![0, 1], None));
    let hotel = Row { text: "The Example Park Hotel, 5 Sample Rd, Shelbyville, IL", categorized: true };
    let e = m.pick_explained("example park", &[Row::from("Example Park, Springfield, IL"), hotel], &o);
    assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, Some(0)));
    let after = [
        "Jane Q. Example Park Suites", "Jane Q. Example Park Towers", "The Jane Q. Example Park Residences", "Jane Q. Example Park Apartment Homes",
        "Jane Q. Example Park Zoo", "Jane Q. Example Park Pavilion", "Jane Q. Example Park Theater", "Jane Q. Example Park Club",
        "Jane Q. Example Park Center", "Jane Q. Example Park Hotels", "Jane Q. Example Park Stations", "The Example Park Annex West",
    ];
    for name in after {
        let venue = format!("{}, 5 Sample Rd, Springfield, IL 62701", name);
        for (q, prefer) in [("example park, springfield, il", None), ("example park", Some(0))] {
            let e = m.pick_explained(q, &[Row::from("Example Park, Springfield, IL, USA"), Row { text: &venue, categorized: true }], &o);
            assert_eq!((e.outcome, e.same.clone(), e.prefer_on_read), (Outcome::Ambiguous, vec![0, 1], prefer), "{} / {}", q, name);
        }
    }
    // a direction or age word before the name may name another place ("North Example Park")
    for name in ["North Example Park", "Old Example Park", "Upper Example Park", "NE Example Park", "Little Example Park", "New Example Park"] {
        let venue = format!("{}, 5 Sample Rd, Springfield, IL 62701", name);
        let e = m.pick_explained("example park, springfield, il", &[Row::from("Example Park, Springfield, IL, USA"), Row { text: &venue, categorized: true }], &o);
        assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, None), "{}", name);
    }
    let e = m.pick_explained("parc exemple, exempleville", &[Row::from("Parc Exemple, Exempleville, QC"), Row { text: "Vieux Parc Exemple, 5 Rue Modèle, Exempleville, QC", categorized: true }], &PickOptions { country: Some("CA") });
    assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, None));
    // given names and initials before the name are fine, and so is a type word the caller typed
    let e = m.pick_explained("example park, springfield, il", &[Row::from("Example Park, Springfield, IL, USA"), Row { text: "Jane Q. Example Park, 5 Sample Rd, Springfield, IL 62701", categorized: true }], &o);
    assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, Some(1)));
    let e = m.pick_explained("example memorial hospital, exampleton", &[Row::from("Example Memorial Hospital, Exampleton, NY"), Row { text: "Jane Q. Example Memorial Hospital, 5 Sample Rd, Exampleton, NY 10001", categorized: true }], &o);
    assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, Some(1)));
}

/// A read takes the venue the site categorized over a same-name pin only when the caller
/// gave a town or postcode and the venue holds it; with no area from the caller, a read asks.
#[test]
fn a_read_takes_the_venue_only_in_the_callers_area() {
    let m = Matcher::new();
    let o = PickOptions { country: Some("US") };
    let venue = Row { text: "Jane Q. Example Convention Center, 5 Sample Rd, Springfield, MO", categorized: true };
    // with no area, a read takes the one row of the name typed alone instead
    for pin in ["Example Center, Springfield", "Example Center, Springfield, MO", "Example Center, Springfield, IL"] {
        let e = m.pick_explained("example center", &[Row::from(pin), venue], &o);
        assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, Some(0)), "{}", pin);
    }
    let e = m.pick_explained("example center, springfield, mo", &[Row::from("Example Center, Springfield, MO, USA"), venue], &o);
    assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, Some(1)));
    // the exact name only in another town (a borough of its own), the venue in the caller's
    let rows = [Row::from("Example Convention Center, Othertown, NY"), Row { text: "Jane Q. Example Convention Center, 429 Sample Ave, Exampleton, NY 10001", categorized: true }];
    let e = m.pick_explained("example convention center, exampleton, ny", &rows, &o);
    assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, Some(1)));
    let e = m.pick_explained("example convention center", &rows, &o);
    assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, Some(0)));
    // the exact name on a street of its own a mile away, the venue in the caller's town too
    let pin = Row::from("Example Tower, 100 Other St, Exampleton, IL 60601");
    let tower = Row { text: "Jane Q. Example Tower, 5 Sample Rd, Exampleton, IL 60602", categorized: true };
    assert_eq!(m.pick_explained("example tower, exampleton, il", &[pin, tower], &o).prefer_on_read, Some(1));
    assert_eq!(m.pick_explained("example tower, exampleton, il", &[tower, pin], &o).prefer_on_read, Some(0));
    let e = m.pick_explained("example tower", &[pin, tower], &o);
    assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, Some(0)));
    // known gap, accepted: a longer name with a word inside ("Example Dog Park") in the caller's
    // town is taken on a read as if it were the caller's place under its full name
    let e = m.pick_explained("example park, exampleton, il", &[Row::from("Example Park, Exampleton, IL, USA"), Row { text: "Example Dog Park, 5 Sample Rd, Exampleton, IL 60602", categorized: true }], &o);
    assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, Some(1)));
}

/// A same-name row in another town beside a venue whose longer name ends in a place-type word is
/// still a question: `pick`, `compare` and `pick_explained` all keep asking, and a read takes the
/// row of the very name the caller typed alone.
#[test]
fn a_type_word_venue_beside_a_same_name_row_elsewhere_still_asks() {
    let m = Matcher::new();
    let cases: [(&str, &str, [&str; 2]); 7] = [
        ("US", "example memorial", ["Example Memorial, Othertown, NY", "Jane Q. Example Memorial Hospital, 5 Sample Rd, Exampleton, NY 10001"]),
        ("US", "example square", ["Example Square, Othertown, NY", "Jane Q. Example Square Garden, Exampleton, NY"]),
        ("US", "example international", ["Example International, Othertown, CA", "Exampleton Example International Airport, Exampleton, CA"]),
        ("US", "example central", ["Example Central, Othertown, NY", "Exampleton Example Central Terminal, Exampleton, NY"]),
        ("US", "example field", ["Example Field, Othertown, NY", "Jane Q. Example Field Stadium, Exampleton, NY"]),
        ("US", "example cross", ["Example Cross, Othertown", "Exampleton Example Cross Station, Exampleton"]),
        ("GB", "example cross", ["Example Cross, Othertown", "Exampleton Example Cross Station, Exampleton"]),
    ];
    for (cc, q, rows) in cases {
        let e = m.pick_explained(q, &[Row::from(rows[0]), Row { text: rows[1], categorized: true }], &PickOptions { country: Some(cc) });
        assert_eq!((e.outcome, e.same.clone(), e.prefer_on_read), (Outcome::Ambiguous, vec![0, 1], Some(0)), "{} {}", cc, q);
        assert_eq!(m.pick(q, &rows, Some(cc)), Pick::Ambiguous(vec![0, 1]), "{} {}", cc, q);
        assert_eq!(m.compare(q, rows[1], Some(cc)).0, Verdict::Unknown, "{} {}", cc, q);
    }
}

/// A caller who typed a place's whole row gets that row. A name typed alone lets a read take its
/// one row of that very name over rows that only hold the name; two rows of the very name still ask
/// with nothing for a read to take.
#[test]
fn the_callers_own_row_matches_and_a_read_takes_a_names_one_row() {
    let m = Matcher::new();
    let rows = ["Example Park, Exampleton, CA", "The Example Park, Exampleton, CA"];
    let e = explain(&m, "example park, exampleton, ca", &rows);
    assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(0), vec![0]));
    let e = explain(&m, "Example Park", &rows);
    assert_eq!((e.outcome, e.same.clone(), e.prefer_on_read), (Outcome::Ambiguous, vec![0, 1], Some(0)));
    let e = explain(&m, "Example Park", &["Example Park, Exampleton, CA", "Example Park, Othertown, CA", "The Example Park, Exampleton, CA"]);
    assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, None));
    // the caller's own text as one row beside other places of that name still asks
    let e = explain(&m, "Example Park", &["Example Park", "Example Park, Exampleton, CA", "Example Park, Othertown, CA"]);
    assert_eq!(e.outcome, Outcome::Ambiguous);
}

#[test]
fn named_rows_say_why_they_are_not_the_place() {
    let m = Matcher::new();
    let rows = ["Example Park, Exampleton, CA", "Example Park Ferry Terminal, Exampleton, CA", "Example Park, Othertown, NV", "See more results for Example Park, Exampleton, CA"];
    let e = explain(&m, "Example Park, Exampleton, CA", &rows);
    assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(0), vec![0]));
    let why: Vec<(Verdict, Vec<&str>)> = e.rows.iter().map(|r| (r.verdict, r.reasons.clone())).collect();
    assert_eq!(why, vec![(Verdict::Same, vec![]), (Verdict::Different, vec!["place_name"]), (Verdict::Different, vec!["area"]), (Verdict::Different, vec!["control"])]);
}

/// A picker that takes the site's first row of the place still learns the unit is not listed there.
#[test]
fn each_row_of_the_place_carries_its_own_notes() {
    let m = Matcher::new();
    let e = explain(&m, "10 Example St, Apt 4, Springfield, IL", &["10 Example St, Springfield, IL", "10 Example St, Apt 4, Springfield, IL"]);
    assert_eq!((e.outcome, e.index, e.same.clone(), e.notes.clone()), (Outcome::Match, Some(1), vec![0, 1], vec![]));
    assert_eq!(e.rows[0].notes, vec!["unit_not_listed"]);
    assert!(e.rows[1].notes.is_empty());
}

#[test]
fn the_json_form_carries_every_field() {
    let m = Matcher::new();
    let e = explain(&m, "10 Example St, Apt 4, Springfield, IL", &["10 Example St, Springfield, IL 62701", "11 Example St, Springfield, IL"]);
    let j: serde_json::Value = serde_json::from_str(&e.to_json()).unwrap();
    assert_eq!(
        j,
        serde_json::json!({
            "outcome": "match", "index": 0, "same": [0], "reasons": [], "notes": ["unit_not_listed"],
            "cross_script": false, "prefer_on_read": null,
            "rows": [{"verdict": "same", "reasons": [], "notes": ["unit_not_listed"]}, {"verdict": "different", "reasons": ["house_number"], "notes": []}],
            "unit": "Apt 4", "inferred_country": null, "several_countries": false
        })
    );
}

/// `pick` answers as `pick_explained` does wherever it should: the same row on a match, the same
/// rows on an ambiguous answer, and `none` (or the rows with an added unit) where `pick_explained`
/// asks only about near rows. Ranges are read by `pick_explained` alone.
/// In a city whose street names repeat, another postcode in the caller's district ("W1D") may be a
/// mistyped postcode, so it asks; one in another district is another street of the name.
#[test]
fn a_postcode_in_the_callers_district_asks() {
    let m = Matcher::new();
    let ask = |row: &str| m.pick_explained("1 Example St, London W1D 1AN", &[Row::from(row)], &PickOptions { country: Some("GB") });
    for row in ["1 Example St, London W1D 2HP", "1 Example St, London W1D 1BB"] {
        let e = ask(row);
        assert_eq!((e.outcome, e.reasons.clone()), (Outcome::Ambiguous, vec!["postcode_differs"]), "{}", row);
    }
    for row in ["1 Example St, London W1F 1AA", "1 Example St, London SW1A 1AA"] {
        assert_eq!(ask(row).outcome, Outcome::None, "{}", row);
    }
}

#[test]
fn pick_agrees_with_pick_explained() {
    let m = Matcher::new();
    let near = ["unit_not_given", "postcode_differs", "number_not_listed", "number_range"];
    for text in [include_str!("../../../tests/cases.jsonl"), include_str!("../../../tests/place-names.jsonl")] {
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let c: serde_json::Value = serde_json::from_str(line).unwrap();
            let q = c["query"].as_str().unwrap();
            let cc = c["country"].as_str();
            let cands: Vec<&str> = c["candidates"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
            let rows: Vec<Row> = cands.iter().map(|&t| Row::from(t)).collect();
            let e = m.pick_explained(q, &rows, &PickOptions { country: cc });
            if e.rows.iter().any(|r| r.reasons.iter().any(|x| matches!(*x, "house_number_range" | "number_range"))) {
                continue;
            }
            let want = match e.outcome {
                Outcome::Match => Pick::Match(e.index.unwrap()),
                Outcome::None => Pick::None,
                // a lone row under another town's name is asked about as a near row is
                Outcome::Ambiguous if e.reasons.iter().all(|r| near.contains(r) || (*r == "place_unconfirmed" && e.same.iter().all(|&i| e.rows[i].verdict == Verdict::Different))) => {
                    let units: Vec<usize> = e.same.iter().copied().filter(|&i| e.rows[i].reasons.contains(&"unit_not_given")).collect();
                    if units.is_empty() {
                        Pick::None
                    } else {
                        Pick::Ambiguous(units)
                    }
                }
                Outcome::Ambiguous => Pick::Ambiguous(e.same.clone()),
            };
            assert_eq!(m.pick(q, &cands, cc), want, "{}", c["id"]);
        }
    }
}

#[test]
fn readme_explained_example() {
    let m = Matcher::new();
    let rows = [Row::from("Example Hotel, 10 Example St, Springfield, IL 62701"), Row::from("10 Example St, Springfield, IL 62701")];
    let e = m.pick_explained("10 Example St, Apt 4, Springfield, IL", &rows, &PickOptions { country: Some("US") });
    assert_eq!(e.outcome, Outcome::Match);
    assert_eq!(e.index, Some(1));
    assert_eq!(e.same, vec![0, 1]);
    assert_eq!(e.notes, vec!["unit_not_listed"]);
}

/// The caller's unit comes back as the caller wrote it, whatever the outcome, so a picker can type
/// it into the site's own unit field.
#[test]
fn the_callers_unit_comes_back_as_written() {
    let m = Matcher::new();
    let unit = |q: &str| explain(&m, q, &["1 Example St, Exampleton, IL 60000"]).unit;
    assert_eq!(unit("350 Example Ave Apt 3, Exampleton, IL 60000").as_deref(), Some("Apt 3"));
    assert_eq!(unit("1 Example St #4B, Exampleton, IL").as_deref(), Some("#4B"));
    assert_eq!(unit("Suite 200, 1 Example St, Exampleton, IL").as_deref(), Some("Suite 200"));
    assert_eq!(unit("1 Example St, Fl 2, Exampleton, IL").as_deref(), Some("Fl 2"));
    assert_eq!(unit("1 Example St, Exampleton, IL 60000"), None);
    // a state code before a ZIP code is no unit
    assert_eq!(unit("1 Example St, Exampleton, FL 32500"), None);
}

/// With no country given, the texts are read by the one country they show, and never against a
/// country the caller gave.
#[test]
fn a_country_the_texts_show_is_read_when_none_is_given() {
    let m = Matcher::new();
    let inferred = |q: &str, rows: &[&str]| explain_in(&m, None, q, rows).inferred_country;
    // a state with its ZIP code, a province with its postcode, a country's name
    assert_eq!(inferred("1 Example St, Exampleton, IL 60000", &["1 Example St, Exampleton, IL 60000"]).as_deref(), Some("US"));
    assert_eq!(inferred("1 Example St, Exampleton, ON K1A 0B1", &["1 Example St, Exampleton, ON K1A 0B1"]).as_deref(), Some("CA"));
    assert_eq!(inferred("Rue Exemple 5, 1000 Bruxelles, Belgium", &["Rue Exemple 5, 1000 Bruxelles"]).as_deref(), Some("BE"));
    // the rows show it and the caller's state or ZIP code fits it, or the caller gives no place
    assert_eq!(inferred("Example Park, Exampleton, CA", &["Example Park, Exampleton, CA, USA"]).as_deref(), Some("US"));
    assert_eq!(inferred("1 Example St, Exampleton, FL", &["1 Example St, Exampleton 32500"]).as_deref(), Some("US"));
    assert_eq!(inferred("12 Example St", &["12 Example St, Exampleton, IL 60000"]).as_deref(), Some("US"));
    // the caller's own country decides, and a row that shows another is another place
    assert_eq!(inferred("1 Example St, Exampleton, IL 60000", &["1 Example St, Exampleton, ON, Canada"]).as_deref(), Some("US"));
    let e = explain_in(&m, None, "1 Example St, Exampleton, IL 60000", &["1 Example St, Exampleton, ON, Canada"]);
    assert_eq!((e.outcome, e.rows[0].reasons.clone()), (Outcome::None, vec!["country"]));
    assert_eq!(inferred("Example Park, London, United Kingdom", &["Example Park, London, Ontario"]).as_deref(), Some("GB"));
    // rows of two countries and nothing from the caller, or too little to tell: none, and the
    // texts are read with no country
    assert_eq!(inferred("12 Example St, Exampleton", &["12 Example St, Exampleton, IL 60000", "12 Example St, Exampleton, ON K1A 0B1"]), None);
    assert_eq!(inferred("12 Example St, Springfield", &["12 Example St, Springfield"]), None);
    assert_eq!(inferred("Example Park, Exampleton, CA", &["Example Park, Exampleton, CA"]), None);
    // a country the caller gives is never replaced
    let e = explain_in(&m, Some("CA"), "1 Example St, Exampleton, IL 60000", &["1 Example St, Exampleton, IL 60000"]);
    assert_eq!(e.inferred_country, None);
    // read as the United States, the hyphenated listing is a range holding the caller's number
    let e = explain_in(&m, None, "12 Example St, Springfield, IL 62701", &["10-14 Example St, Springfield, IL 62701"]);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(0)));
}

/// Read by each country the rows show, two places ask even when both take the same row; among the
/// rows of the caller's place, the one that names the caller's business is taken.
#[test]
fn two_countries_places_ask_and_the_row_naming_the_callers_business_is_taken() {
    let m = Matcher::new();
    // a row with no country beside rows in Washington and British Columbia
    let e = explain_in(&m, None, "10 Main St, Vancouver", &["10 Main St, Vancouver", "Cafe A, 10 Main St, Vancouver, WA", "Cafe B, 10 Main St, Vancouver, BC"]);
    assert_eq!((e.outcome, e.reasons), (Outcome::Ambiguous, vec!["several_places"]));
    // the row with no country names the caller's business: still asked, and a caller in the US
    // gets the row in Washington
    let rows = ["Example Cafe, 10 Main St, Vancouver", "10 Main St, Vancouver, WA 98660", "10 Main St, Vancouver, BC"];
    assert_eq!(explain_in(&m, None, "Example Cafe, 10 Main St, Vancouver", &rows).outcome, Outcome::Ambiguous);
    let e = explain(&m, "Example Cafe, 10 Main St, Vancouver", &rows);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(1)));
    // and the row PlaceMatch takes among the rows in Washington
    let rows = ["Other Grill, 10 Main St, Vancouver, WA 98660", "10 Main St, Vancouver, WA 98660", "10 Main St, Vancouver", "10 Main St, Vancouver, BC"];
    assert_eq!(explain(&m, "10 Main St, Vancouver", &rows).index, Some(1));
    // and lists only the rows that show the caller's country
    let e = explain(&m, "10 Main St, Perth", &["10 Main St, Perth", "10 Main St, Perth, TX", "10 Main St, Perth, ON"]);
    assert_eq!((e.outcome, e.index, e.same), (Outcome::Match, Some(1), vec![1]));
    // but asks when a row of the place says more than that row and the caller (another of the
    // country's regions), or that row's state is another country's too
    assert_eq!(explain(&m, "10 Main St, Perth", &["10 Main St, Perth", "10 Main St, Perth, WA", "10 Main St, Perth WA 6000"]).outcome, Outcome::Ambiguous);
    // or the caller wrote what that row does not
    assert_eq!(explain(&m, "10 Main St, Kingston, Jamaica", &["10 Main St, Kingston, Jamaica", "10 Main St, Kingston, NY 12401", "10 Main St, Kingston, ON"]).outcome, Outcome::Ambiguous);
    // and a row taken that shows the caller's country lists only the rows that show it
    let e = explain_in(&m, None, "Example Cafe, 10 Main St, Kingston, USA", &["10 Main St, Kingston, Jamaica", "Example Cafe, 10 Main St, Kingston, USA", "10 Main St, Kingston, ON"]);
    assert_eq!((e.outcome, e.index, e.same), (Outcome::Match, Some(1), vec![1]));
    assert_eq!(explain_in(&m, Some("AU"), "10 Main St, Richmond", &["10 Main St, Richmond 2753", "10 Main St, Richmond, VIC", "10 Main St, Richmond, BC"]).outcome, Outcome::Ambiguous);
    assert_eq!(explain_in(&m, Some("CA"), "10 Main St, London", &["10 Main St, London", "10 Main St, London, ON", "10 Main St, London V6B 1A1", "10 Main St, London, KY"]).outcome, Outcome::Ambiguous);
    // but asks when a row left out for its country shows the caller's (a business name opening
    // with a number may be misread)
    let rows = ["1450 Example St, Exampleton, NV 89501", "1450 Example St, Exampleton", "24 Hour Fitness, 1450 Example St, Exampleton, CA"];
    assert_eq!(explain(&m, "1450 Example St, Exampleton", &rows).outcome, Outcome::Ambiguous);
    // one country's question beside another's match on the same rows asks, and so does each
    // country's question, and a country guessed from the rows when a row in another would be the
    // place too
    assert_eq!(explain_in(&m, None, "10 Main St, Kingston", &["10 Main St, Kingston, Jamaica", "10 Main St, Kingston, NY 12401", "10 Main St, Kingston, ON"]).outcome, Outcome::Ambiguous);
    assert_eq!(explain_in(&m, None, "10 Main St, Springfield", &["10 Main St, Springfield, QLD", "10 Main St, Springfield, WA"]).outcome, Outcome::Ambiguous);
    assert_eq!(explain_in(&m, None, "10 Main St, Perth", &["10 Main St, Perth, NSW", "10 Main St, Perth, Jamaica"]).outcome, Outcome::Ambiguous);
    assert_eq!(explain_in(&m, None, "12 Example St", &["12 Example St", "12 Example St, Springfield, IL 62701", "12 Example St, London, ON"]).outcome, Outcome::Ambiguous);
    assert_eq!(explain_in(&m, None, "Example Cafe, 12 Example St", &["12 Example St, Springfield", "Example Cafe, 12 Example St, Springfield, IL 62701", "12 Example St, Springfield, ON"]).outcome, Outcome::Ambiguous);
    let rows = ["Other Grill, 12 Example St, Springfield, IL 62701", "12 Example St, Springfield, IL 62701", "Example Cafe, 12 Example St, Springfield, IL 62701"];
    let e = explain(&m, "Example Cafe, 12 Example St, Springfield, IL 62701", &rows);
    assert_eq!((e.outcome, e.index, e.same), (Outcome::Match, Some(2), vec![0, 1, 2]));
    // but not one that shows a place the caller did not write and the address row does not (a
    // business name's words are not the caller's place), or one that shows nothing of the caller's
    // country where the address row does
    let rows = ["Example Cafe, 10 Main St, Vancouver", "10 Main St, Vancouver, WA 98660", "10 Main St, Vancouver, Canada"];
    assert_eq!(explain(&m, "Example Cafe, 10 Main St, Vancouver", &rows).index, Some(1));
    for (cc, q, rows) in [
        ("US", "Example Cafe, 10 Main St, Perth", ["10 Main St, Perth, TX", "Example Cafe, 10 Main St, Perth, NSW"]),
        ("GB", "Example Cafe, 10 Main St, Richmond", ["10 Main St, Richmond", "Example Cafe, 10 Main St, Richmond, QLD"]),
        ("US", "Example Cafe, 10 Main St, Kingston", ["10 Main St, Kingston, NY 12401", "Example Cafe, 10 Main St, Kingston, Jamaica"]),
        ("US", "Example Cafe, 10 Main St, London", ["10 Main St, London, KY 40741", "Example Cafe, 10 Main St, London ON"]),
        ("AU", "Example Cafe, 12 Main St, Exampleton", ["12 Main St, Exampleton, NSW", "Example Cafe, 12 Main St, Exampleton 4000"]),
        ("AU", "Example Cafe, 4000 Main St, Exampleton", ["4000 Main St, Exampleton, NSW", "Example Cafe, 4000 Main St, Exampleton 4000"]),
        ("US", "Jamaica Grill, 10 Main St, Kingston", ["10 Main St, Kingston, NY 12401", "Jamaica Grill, 10 Main St, Kingston, Jamaica"]),
        ("US", "Cafe On Main, 10 Main St, London", ["10 Main St, London, KY 40741", "Cafe On Main, 10 Main St, London ON"]),
    ] {
        assert_eq!(explain_in(&m, Some(cc), q, &rows).index, Some(0));
    }
    // beside a business whose name opens with a number: another row of the place gives the postcode
    let rows = ["1450 Example St, Exampleton, CA 95999", "Example Cafe, 1450 Example St, Exampleton, CA", "7-Eleven, 1450 Example St, Exampleton, CA 95999"];
    let e = explain(&m, "Example Cafe, 1450 Example St, 95999", &rows);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(1)));
}

/// A question about rows of two countries, each read by its own, says so (`several_countries`);
/// one about places in one country does not.
#[test]
fn a_question_across_countries_says_so() {
    let m = Matcher::new();
    let asked = |q: &str, rows: &[&str]| {
        let e = explain_in(&m, None, q, rows);
        (e.reasons, e.several_countries)
    };
    let rows = ["Example Cafe, Portland", "Example Cafe, Portland, OR 97201", "Example Cafe, Vancouver, BC V6B 1A1"];
    assert_eq!(asked("Example Cafe, Portland", &rows), (vec!["several_places"], true));
    let rows = ["Example Cafe, Kingston", "Example Cafe, Kingston, NY", "Example Cafe, Kingston upon Thames KT1 1AA"];
    assert_eq!(asked("Example Cafe, Kingston", &rows), (vec!["several_places"], true));
    let rows = ["Example Cafe, St. John's, NL", "Example Cafe, St. John's, NL A1C 1A1"];
    assert_eq!(asked("Example Cafe", &rows), (vec!["several_places"], false));
}

/// A ZIP code tells the zone of states it is in: one outside the caller's state is another place,
/// one inside it confirms the state a row leaves out.
#[test]
fn a_zip_code_outside_the_callers_state_is_another_place() {
    let m = Matcher::new();
    let e = explain(&m, "1 Example St, Exampleton, PA", &["1 Example St, Exampleton 60000"]);
    assert_eq!(e.outcome, Outcome::None);
    let e = explain(&m, "1 Example St, Exampleton, CA", &["1 Example St, Exampleton 93600"]);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(0)));
    // a row that leaves out only the state, with nothing that contradicts the caller, is taken
    let e = explain(&m, "1 Example St, Exampleton, IL", &["1 Example St, Exampleton"]);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(0)));
    // one that leaves out the caller's ZIP code too confirms neither, and asks
    let e = explain(&m, "1 Example St, Exampleton, IL 60000", &["1 Example St, Exampleton"]);
    assert_eq!((e.outcome, e.reasons), (Outcome::Ambiguous, vec!["place_unconfirmed"]));
    // a place's listing by name, street and town alone too: it is the one row asked about
    let e = explain(&m, "1 Example Building, Suite 5, Example City, CA 94000", &["Example Building, 1 Example Bldg, Example City", "Example Building Garage, 5 Sample St, Example City"]);
    assert_eq!((e.outcome, e.same), (Outcome::Ambiguous, vec![0]));
    // so does one beside the same address in another state, which it may be
    for rows in [["1 Example St, Exampleton", "1 Example St, Exampleton, WI"], ["1 Example St, Exampleton, WI", "1 Example St, Exampleton"]] {
        let e = explain(&m, "1 Example St, Exampleton, IL", &rows);
        assert_eq!(e.outcome, Outcome::Ambiguous, "{:?}", rows);
    }
}

/// A town named like its region ("New York, NY", "Washington, DC") is a town in that region, for
/// `in_area` too: the venue in the city fits the caller's area, and a row in another town does not.
#[test]
fn a_town_named_like_its_state_is_the_callers_area() {
    let m = Matcher::new();
    let us = Some("US");
    assert!(m.in_area("Example Center, New York, NY", "Jane Q. Example Convention Center, 429 Sample Ave, New York, NY 10001, USA", us));
    assert!(m.in_area("Example Center, New York, NY", "Example Center, New York, NY, USA", us));
    assert!(m.in_area("Example Center, Washington, DC", "Jane Q. Example Convention Center, 5 Sample Ave NW, Washington, DC 20001, USA", us));
    assert!(!m.in_area("Example Center, New York, NY", "Jane Q. Example Center, 5 Sample Ave, Albany, NY 12207, USA", us));
    assert!(!m.in_area("Example Center, Washington, DC", "Jane Q. Example Center, 5 Sample Ave, Seattle, WA 98101, USA", us));
    assert!(!m.in_area("Example Center, New York, NY", "Example Center, Otherton, NY, USA", us));
    // a ZIP code alone is an area too
    assert!(m.in_area("Example Tower, 94133", "Example Tower, 5 Sample St, Exampleton, CA 94133, USA", us));
}

/// Rows asked about are only those that may be the caller's place: another street that holds the
/// caller's town in its name, or a place of another name, is never among them.
#[test]
fn rows_asked_about_may_each_be_the_place() {
    let m = Matcher::new();
    let e = explain(&m, "1 Example St, Exampleton, IL", &["1 Exampleton Rd, Sampleton, IL, USA", "1 Example St, Exampleton, NY, USA"]);
    assert_eq!((e.outcome, e.same.clone()), (Outcome::None, vec![]));
    let e = explain(&m, "Example Park, Exampleton, CA", &["The Example Park, Exampleton, CA, USA", "Example Gardens, Exampleton, CA"]);
    assert_eq!((e.outcome, e.same), (Outcome::Ambiguous, vec![0]));
}

#[test]
fn the_callers_town_as_written_wins_over_a_hyphenated_form() {
    let m = Matcher::new();
    let opts = PickOptions { country: Some("DE") };
    let rows = [Row::from("Beispielweg 3, Berlin-Mitte, Germany"), Row::from("Beispielweg 3, Berlin, Germany")];
    let e = m.pick_explained("Beispielweg 3, Berlin, Germany", &rows, &opts);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(1)));
    let opts = PickOptions { country: Some("US") };
    let rows = [Row::from("1 Example St, Dallas-Fort Worth, TX"), Row::from("1 Example St, Dallas, TX")];
    let e = m.pick_explained("1 Example St, Dallas, TX", &rows, &opts);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(1)));
}

#[test]
fn a_row_that_adds_a_place_is_asked_about_beside_a_hyphenated_form_of_the_town() {
    let m = Matcher::new();
    let opts = PickOptions { country: Some("DE") };
    // the hyphenated row may be the caller's town with a district; the other adds a place the
    // caller did not write, so neither is taken
    let rows = [Row::from("Beispielplatz 8, Munich-Altstadt-Lehel, Germany"), Row::from("Beispielplatz 8, Sampledorf, Munich, Germany")];
    let e = m.pick_explained("Beispielplatz 8, Munich, Germany", &rows, &opts);
    assert_eq!((e.outcome, e.same.clone(), e.reasons.clone()), (Outcome::Ambiguous, vec![0, 1], vec!["place_unconfirmed"]));
    // a row that adds nothing is still taken
    let rows = [Row::from("Beispielplatz 8, Munich-Altstadt-Lehel, Germany"), Row::from("Beispielplatz 8, Munich, Germany")];
    let e = m.pick_explained("Beispielplatz 8, Munich, Germany", &rows, &opts);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(1)));
}

#[test]
fn a_named_place_is_read_across_a_dash_and_without_its_short_code() {
    let m = Matcher::new();
    let rows = [
        "Example International Airport (EXA) — 400 Sample Rd",
        "Terminal 1 — Example International Airport",
        "Terminal 2 — Example International Airport",
        "International Terminal — Example International Airport",
    ];
    for country in [Some("US"), None] {
        let explained: Vec<Row> = rows.iter().map(|&t| Row::from(t)).collect();
        let e = m.pick_explained("Example International Airport", &explained, &PickOptions { country });
        assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(0), vec![0]), "{:?}", country);
        assert!(e.rows[1..].iter().all(|r| r.verdict == Verdict::Different));
    }
}

#[test]
fn rows_of_a_named_place_with_no_town_are_all_offered() {
    let m = Matcher::new();
    let rows = [
        Row::from("Exampleton Example Terminal — 1 Example Plaza"),
        Row { text: "Example Building — 1 Example Plaza", categorized: true },
        Row::from("XB Example Building (Gate B)"),
        Row::from("Example Building — 88 Sample Ctr"),
        Row::from("The Sample Promenade/Example Building"),
    ];
    let e = m.pick_explained("Example Building, Exampleton, CA", &rows, &PickOptions { country: Some("US") });
    // the caller gave a town and no row states one: ask, offering every row of the name, and let
    // no row be taken on a read
    assert_eq!((e.outcome, e.same.clone(), e.reasons.clone(), e.prefer_on_read), (Outcome::Ambiguous, vec![1, 2, 3, 4], vec!["place_unconfirmed"], None));
    assert_eq!(e.rows[0].verdict, Verdict::Different);
}

#[test]
fn exact_name_rows_on_two_streets_after_a_dash_are_two_places() {
    let m = Matcher::new();
    let rows = [
        Row::from("Exampleton Example Terminal — 1 Example Bldg, Exampleton, CA"),
        Row { text: "Example Building — 1 Example Bldg, Exampleton, CA", categorized: true },
        Row::from("Exampleton Example Building (Gate B) — Example Station, Exampleton, CA"),
        Row::from("Example Building — 88 Sample Ctr, Exampleton, CA"),
        Row::from("The Sample Promenade/Example Building — Exampleton, CA"),
    ];
    let e = m.pick_explained("Example Building, Exampleton, CA", &rows, &PickOptions { country: Some("US") });
    // both exact-name rows state the caller's town and are confirmed; on two streets they are two
    // places, so the answer asks, with the longer names as choices, and a read takes none
    assert_eq!((e.outcome, e.same.clone(), e.reasons.clone(), e.prefer_on_read), (Outcome::Ambiguous, vec![1, 2, 3, 4], vec!["several_places", "place_name_variant"], None));
    assert_eq!((e.rows[1].verdict, e.rows[3].verdict), (Verdict::Same, Verdict::Same));
}

#[test]
fn terminals_that_name_the_airport_after_a_dash_do_not_take_its_match() {
    let m = Matcher::new();
    let texts = [
        "Example International Airport (EXA) — 400 Sample Rd, Exampleton, CA",
        "Terminal 3 (Door 7) — Example International Airport (EXA)",
        "Sample Air Terminal 4 — Example International Airport (EXA)",
        "Terminal 2 — Example International Airport (EXA)",
        "Jane Example Terminal 1 — Example International Airport (EXA)",
    ];
    for country in [Some("US"), None] {
        for categorized in [false, true] {
            let rows: Vec<Row> = texts.iter().map(|&text| Row { text, categorized }).collect();
            let e = m.pick_explained("Example International Airport", &rows, &PickOptions { country });
            assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(0), vec![0]), "{:?} {}", country, categorized);
        }
    }
}

#[test]
fn the_bare_address_is_taken_beside_places_named_at_it() {
    let m = Matcher::new();
    // a site lists the address alone and several places at its number, one named after the address
    // itself; a caller who typed only the address gets the address, and every row is the place
    let rows = [
        "1 Sample Ridge Blvd, Exampleton, CA",
        "Example Tower, 1 Sample Ridge Blvd, Exampleton, CA",
        "1 Sample Ridge Blvd Parking, 1 Sample Ridge Blvd, Exampleton, CA",
        "Sample Ridge Neighbors, 1 Sample Ridge Blvd, Exampleton, CA",
    ];
    let e = explain(&m, "1 Sample Ridge Blvd, Exampleton, CA 90001", &rows);
    assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(0), vec![0, 1, 2, 3]));
    assert!(e.reasons.is_empty() && e.notes.is_empty() && e.prefer_on_read.is_none());
    // a part that adds a direction or a unit to the address is no place's name: it is still asked
    // about, or loses to the address alone
    let e = explain(&m, "1 Sample Ridge Blvd, Exampleton, CA 90001", &["1 Sample Ridge Blvd North, 1 Sample Ridge Blvd, Exampleton, CA", rows[0]]);
    assert_eq!(e.outcome, Outcome::Ambiguous);
    let e = explain(&m, "1 Sample Ridge Blvd, Exampleton, CA 90001", &["1 Sample Ridge Blvd Apt 4, 1 Sample Ridge Blvd, Exampleton, CA", rows[0]]);
    assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(1), vec![1]));
}

#[test]
fn a_town_in_brackets_and_a_basement_floor_tell_places_apart() {
    let m = Matcher::new();
    // a short town or district in brackets, in Hangul or kanji, is read as one, as after a comma
    assert_eq!(explain_in(&m, Some("KR"), "경기도 수원시 팔달구 예제로 12", &["팔달구 예제로 12 (성남시)"]).outcome, Outcome::None);
    assert_eq!(explain_in(&m, Some("JP"), "東京都港区六本木6-10-1", &["港区六本木6-10-1 (大阪府)"]).outcome, Outcome::None);
    assert_eq!(explain_in(&m, Some("KR"), "서울 송파구 예제로 300 (잠실동)", &["서울 송파구 예제로 300 (신천동)"]).outcome, Outcome::None);
    assert_eq!(explain_in(&m, Some("KR"), "서울 송파구 예제로 300 (잠실동)", &["서울 송파구 예제로 300 (잠실동)"]).outcome, Outcome::Match);
    // an article in brackets after a name is still left out
    assert_eq!(explain_in(&m, Some("MX"), "Avenida Constitución (de la) 120, Monterrey", &["Avenida Constitución 120, Monterrey"]).outcome, Outcome::Match);
    // and so is a short part in brackets between a street and its number, which would part them
    assert_eq!(explain_in(&m, Some("KR"), "서울 송파구 예제로(신천동) 300", &["서울 송파구 신천동 300"]).outcome, Outcome::None);
    // and so is one in a name before the address, which is not the place's town
    assert_eq!(explain_in(&m, Some("CN"), "北京市朝阳区例路100号", &["例科技(北京)有限公司, 长春市朝阳区例路100号"]).outcome, Outcome::None);
    // a basement floor ("B1층", "지하1층", "地下1階") is not the floor of that number above ground
    let q = "서울특별시 송파구 예제로 300 1층";
    assert_eq!(explain_in(&m, Some("KR"), q, &["서울 송파구 예제로 300 B1층"]).outcome, Outcome::None);
    let e = explain_in(&m, Some("KR"), q, &["서울 송파구 예제로 300 B1층", "서울 송파구 예제로 300 1층"]);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(1)));
    assert_eq!(explain_in(&m, Some("KR"), "서울 송파구 예제로 300 B1층", &["서울 송파구 예제로 300 지하1층"]).outcome, Outcome::Match);
    assert_eq!(explain_in(&m, Some("JP"), "東京都港区六本木6-10-1 1階", &["東京都港区六本木6-10-1 地下1階"]).outcome, Outcome::None);
    assert_eq!(explain_in(&m, Some("JP"), "東京都港区六本木6-10-1、地下1階", &["東京都港区六本木6-10-1 地下1階"]).outcome, Outcome::Match);
    // and the number before it stays the house number, on its own street
    assert_eq!(explain_in(&m, Some("KR"), "서울 송파구 예제로 300 지하1층", &["서울 송파구 예제로 지하1층"]).outcome, Outcome::None);
    assert_eq!(explain_in(&m, Some("KR"), "서울 송파구 예제로 300 B1층", &["서울 송파구 다른로 300 B1층"]).outcome, Outcome::None);
    assert_eq!(explain_in(&m, Some("KR"), "서울 송파구 예제로 300 지하1~지하2층", &["서울 송파구 다른로 500 지하1~지하2층"]).outcome, Outcome::None);
}

#[test]
fn a_town_written_with_its_district_is_the_callers_town_only_under_the_district_rule() {
    let m = Matcher::new();
    let de = PickOptions { country: Some("DE") };
    let on = Rules { district_may_differ: true };
    let row = [Row::from("Beispielplatz 8, 80331 München-Altstadt-Lehel, Germany")];
    // off by default: another town
    let e = m.pick_explained("Beispielplatz 8, 80331 München, Germany", &row, &de);
    assert_eq!(e.outcome, Outcome::None);
    // on: the caller's town, written in English or as the site writes it
    let e = m.pick_explained_with("Beispielplatz 8, 80331 München, Germany", &row, &de, &on);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(0)));
    let e = m.pick_explained_with("Beispielplatz 8, 80331 Munich, Germany", &row, &de, &on);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(0)));
    // on, but no postcode on one side, or another postcode: not settled by the town's first word
    let e = m.pick_explained_with("Beispielplatz 8, München, Germany", &row, &de, &on);
    assert_ne!(e.outcome, Outcome::Match);
    let e = m.pick_explained_with("Beispielplatz 8, 80333 München, Germany", &row, &de, &on);
    assert_ne!(e.outcome, Outcome::Match);
    // on, a town that only starts the same way is another town
    let row2 = [Row::from("Beispielweg 3, 12345 Exampleburgdorf, Germany")];
    let e = m.pick_explained_with("Beispielweg 3, 12345 Exampleburg, Germany", &row2, &de, &on);
    assert_ne!(e.outcome, Outcome::Match);
    // never in the US, where the ZIP code decides instead, with the rule on or off: the same
    // house under the caller's own ZIP code is the caller's place, and under another one it is not
    let us = PickOptions { country: Some("US") };
    let row3 = [Row::from("1 Example St, Exampleton-North, IL 60601")];
    let e = m.pick_explained_with("1 Example St, Exampleton, IL 60601", &row3, &us, &on);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(0)));
    let e = m.pick_explained("1 Example St, Exampleton, IL 60601", &row3, &us);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(0)));
    let e = m.pick_explained_with("1 Example St, Exampleton, IL 60602", &row3, &us, &on);
    assert_ne!(e.outcome, Outcome::Match);
    let e = m.pick_explained_with("1 Example St, Exampleton, IL", &row3, &us, &on);
    assert_ne!(e.outcome, Outcome::Match);
    // on, never in a US territory either
    let pr = PickOptions { country: Some("PR") };
    let row4 = [Row::from("1 Example St, Exampleton-Norte, PR 00901")];
    let e = m.pick_explained_with("1 Example St, Exampleton, PR 00901", &row4, &pr, &on);
    assert_ne!(e.outcome, Outcome::Match);
    // the rule ends with its pick
    let e = m.pick_explained("Beispielplatz 8, 80331 München, Germany", &row, &de);
    assert_eq!(e.outcome, Outcome::None);
}

#[test]
fn a_postal_code_given_alone_is_the_row_that_lists_that_code_before_its_town() {
    let m = Matcher::new();
    // a map service lists a postal code's area as the code, then its town: no house number
    let rows = ["62701 Exampleton, IL, USA", "62701 South Example Street, Sampleton, KS, USA", "62701 East 12th Place, Otherton, OK, USA"];
    let e = explain(&m, "62701", &rows);
    assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(0), vec![0]));
    // the rows that put a street after the number stay houses on that street
    assert_eq!(e.rows[1].verdict, Verdict::Different);
    assert_eq!(e.rows[2].verdict, Verdict::Different);
    // with no country given, read from the rows
    let rows_given: Vec<Row> = rows.iter().map(|&t| Row::from(t)).collect();
    let e = m.pick_explained("62701", &rows_given, &PickOptions { country: None });
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(0)));
    // the code as a part of its own, and in countries that write the code before the town
    assert_eq!(m.compare("62701", "62701, Exampleton, IL", Some("US")).0, Verdict::Same);
    assert_eq!(m.compare("75001", "75001 Exampleville, France", Some("FR")).0, Verdict::Same);
    assert_eq!(m.compare("10115", "10115 Beispielstadt, Germany", Some("DE")).0, Verdict::Same);
    // another code, or a street after the same number, is not the caller's place
    assert_eq!(explain(&m, "62702", &["62701 Exampleton, IL, USA"]).outcome, Outcome::None);
    assert_eq!(explain(&m, "62701", &["62701 South Example Street, Sampleton, KS, USA"]).outcome, Outcome::None);
    // a caller who gave a street is not read as having given only the code
    assert_ne!(explain(&m, "12 Example St, Exampleton, IL 62701", &["62701 Exampleton, IL, USA"]).outcome, Outcome::Match);
    // the code as a part of its own before a town named like a street ("Example Grove"): that town,
    // while the rows that put a street right after the number stay houses
    let e = explain(&m, "62701", &["62701, Example Grove, IL, USA", "62701 Example Trail, Sampleton, CO, USA"]);
    assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(0), vec![0]));
    assert_eq!(e.rows[1].verdict, Verdict::Different);
    // two listings of the code's area are one place
    let e = explain(&m, "62701", &["62701 Exampleton, IL, USA", "Exampleton, IL 62701, USA"]);
    assert_eq!((e.outcome, e.same.clone()), (Outcome::Match, vec![0, 1]));
}

#[test]
fn a_postal_code_given_alone_is_no_row_whose_first_part_comes_before_another_town() {
    let m = Matcher::new();
    // a part followed by another town after the same number: a street there, not the code's area
    let e = explain(&m, "62701", &["62701 Example, Sampleton, IL, USA", "62701 Sampleton, IL, USA"]);
    assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(1), vec![1]));
    assert_eq!(e.rows[0].verdict, Verdict::Different);
    // the code as a part of its own before a street and then a town: a house on that street
    for row in ["62701, Example Trail, Sampleton, IL, USA", "62701, Example Grove, Sampleton, IL, USA"] {
        assert_eq!(explain(&m, "62701", &[row]).outcome, Outcome::None, "{row}");
        assert_eq!(m.compare("62701", row, Some("US")).0, Verdict::Different, "{row}");
    }
    // the code's area itself still: a town of several words written right after the code, a town
    // with its county, a town with a state and country, a state code written onto the town, a
    // town of several words where postal codes come before the town
    let e = explain(&m, "62701", &["62701 Example Road Sampleton, CO, USA", "62701 New Exampleton, IL, USA"]);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(1)));
    assert_eq!(m.compare("62701", "62701, Exampleton, Example County, IL, USA", Some("US")).0, Verdict::Same);
    assert_eq!(m.compare("62701", "62701, Example Grove, Illinois, 62701, United States", Some("US")).0, Verdict::Same);
    assert_eq!(m.compare("2999", "2999 Sampleton NSW, Australia", Some("AU")).0, Verdict::Same);
    assert_eq!(m.compare("60999", "60999 Beispielstadt am Main, Deutschland", Some("DE")).0, Verdict::Same);
}

#[test]
fn st_before_compass_words_read_as_street_asks_where_the_postcode_differs() {
    let m = Matcher::new();
    // read as Street only after reading "St" as a name took no row; the answer asks as the
    // spelled-out street would
    let e = explain(&m, "12 Example St NW, Exampleton, GA 30999", &["12 Example Street Northwest, Exampleton, GA 30998"]);
    assert_eq!((e.outcome, e.reasons.clone()), (Outcome::Ambiguous, vec!["postcode_differs"]));
    let e = explain(&m, "12 Example St NW, Exampleton, GA 30999", &["12 Example Street Northwest, Exampleton, GA 30999"]);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(0)));
}

#[test]
fn a_korean_road_with_a_number_of_its_own_is_another_road() {
    let m = Matcher::new();
    // a side road ("5길", "1418번길", "5가길") or a numbered neighbourhood ("3가") of the caller's
    // road, on either side and in either script
    for (q, row) in [
        ("서울 예제구 예제로 12", "서울 예제구 예제로5길 12"),
        ("서울 예제구 예제로5길 12", "서울 예제구 예제로 12"),
        ("서울 예제구 예제대로 12", "서울 예제구 예제대로1418번길 12"),
        ("서울 예제구 예제로 12", "서울 예제구 예제로5가길 12"),
        ("서울 예제구 예제로 12", "서울 예제구 예제로3가 12"),
        ("12 Yeje-ro, Yeje-gu, Seoul", "12 Yeje-ro 5-gil, Yeje-gu, Seoul"),
        ("12 Yeje-ro, Yeje-gu, Seoul", "12 Yeje-ro 5na-gil, Yeje-gu, Seoul"),
    ] {
        let e = explain_in(&m, Some("KR"), q, &[row]);
        assert_eq!((e.outcome, e.rows[0].reasons.clone()), (Outcome::None, vec!["street_name"]), "{} {}", q, row);
    }
    // the side road itself is still the caller's road, and a numbered neighbourhood ("2-ga") of
    // the caller's neighbourhood is still the caller's area
    assert_eq!(explain_in(&m, Some("KR"), "12 Yeje-ro 5-gil, Yeje-gu, Seoul", &["서울 예제구 예제로5길 12"]).outcome, Outcome::Match);
    assert_eq!(explain_in(&m, Some("KR"), "12 Yeje-ro, Yeje-dong, Yeje-gu, Seoul", &["12 Yeje-ro, Yejedong 2-ga, Yeje-gu, Seoul"]).outcome, Outcome::Match);
}

#[test]
fn a_business_named_with_a_number_beside_the_callers_full_address_is_the_place() {
    let m = Matcher::new();
    let q = "1450 Example St, Exampleton, CA 95999";
    let plain = "1450 Example St, Exampleton, CA 95999";
    let us = PickOptions { country: Some("US") };
    // a business whose name opens with a number is the caller's place beside the caller's full
    // address, not a unit to ask about: the site categorized it, or its name has a word
    let rows = [Row::from(plain), Row { text: "7-Eleven, 1450 Example St, Exampleton, CA 95999", categorized: true }];
    let e = m.pick_explained(q, &rows, &us);
    assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(0), vec![0, 1]));
    assert!(e.reasons.is_empty() && e.notes.is_empty());
    assert_eq!(e.rows[1].verdict, Verdict::Same);
    let e = explain(&m, q, &[plain, "3rd Street Deli, 1450 Example St, Exampleton, CA 95999"]);
    assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(0), vec![0, 1]));
    let e = explain(&m, q, &[plain, "Example Cafe, 1450 Example St, Exampleton, CA 95999", "99 Ranch Market, 1450 Example St, Exampleton, CA 95999"]);
    assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(0), vec![0, 1, 2]));
    let e = explain(&m, q, &[plain, "7-Eleven, 1450 Example St, Exampleton, CA 95999", "3rd Street Deli, 1450 Example St, Exampleton, CA 95999"]);
    assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(0), vec![0, 1, 2]));
    // a name with no word counts only when the site categorized it
    let numbered = "711, 1450 Example St, Exampleton, CA 95999";
    let e = m.pick_explained(q, &[Row::from(plain), Row { text: numbered, categorized: true }], &us);
    assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(0), vec![0, 1]));
    let e = explain(&m, q, &[plain, numbered]);
    assert_eq!((e.outcome, e.same.clone(), e.reasons.clone()), (Outcome::Ambiguous, vec![0, 1], vec!["several_places", "unit_not_given"]));
    // the row taken is never a business read without its name: here the place listed by a name
    // that is taken by its address
    let rows = [Row { text: "7F, 1450 Example St, Exampleton, CA 95999", categorized: true }, Row::from("24 Hour Sample, 1450 Example St, Exampleton, CA 95999")];
    let e = m.pick_explained(q, &rows, &us);
    assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(1), vec![0, 1]));
}

#[test]
fn a_part_that_may_be_a_unit_beside_the_callers_full_address_still_asks() {
    let m = Matcher::new();
    let q = "1450 Example St, Exampleton, CA 95999";
    let plain = "1450 Example St, Exampleton, CA 95999";
    let asks = |e: Explained| (e.outcome, e.same, e.reasons);
    let ask = (Outcome::Ambiguous, vec![0, 1], vec!["several_places", "unit_not_given"]);
    for lead in ["7", "Bay 12", "7 East Wing", "12 Bay", "Condo 7 Rear", "7 Upstairs", "7 Units", "Gate 7 Annex"] {
        let e = explain(&m, q, &[plain, &format!("{}, 1450 Example St, Exampleton, CA 95999", lead)]);
        assert_eq!(asks(e), ask, "{}", lead);
    }
    // with no town or postcode from the caller, or a unit the caller gave, a business still asks
    let business = "7-Eleven, 1450 Example St, Exampleton, CA 95999";
    assert_eq!(asks(explain(&m, "1450 Example St", &[plain, business])), ask);
    assert_eq!(explain(&m, "1450 Example St, Apt 7, Exampleton, CA 95999", &[plain, business]).outcome, Outcome::Ambiguous);
    // a business under another postcode than the plain row may be another place: still asked about
    let e = explain(&m, "1450 Example St, Exampleton, CA", &["1450 Example St, Exampleton, CA 95998", "7-Eleven, 1450 Example St, Exampleton, CA 95999"]);
    assert_eq!(asks(e), ask);
    // two businesses in two states, or under two postcodes, beside a row that names neither: still
    // asked about, in either order
    let three = |e: Explained| (e.outcome, e.same, e.reasons);
    let ask3 = (Outcome::Ambiguous, vec![0, 1, 2], vec!["several_places", "unit_not_given"]);
    let states = ["1450 Example St, Springfield", "7-Eleven, 1450 Example St, Springfield, IL 62999", "3rd Street Deli, 1450 Example St, Springfield, MO 65999"];
    assert_eq!(three(explain(&m, "1450 Example St, Springfield", &states)), ask3);
    assert_eq!(three(explain(&m, "1450 Example St, Springfield", &[states[2], states[1], states[0]])), ask3);
    let codes = ["1450 Example St, Exampleton, CA", "7-Eleven, 1450 Example St, Exampleton, CA 95998", "3rd Street Deli, 1450 Example St, Exampleton, CA 95999"];
    assert_eq!(three(explain(&m, "1450 Example St, Exampleton, CA", &codes)), ask3);
    // a row that may be the same address elsewhere still asks with a business listed first
    let e = explain(&m, "1 Sample Ridge Blvd, Exampleton, CA 90001", &["7-Eleven, 1 Sample Ridge Blvd, Exampleton, CA", "1 Sample Ridge Blvd North, 1 Sample Ridge Blvd, Exampleton, CA", "1 Sample Ridge Blvd, Exampleton, CA"]);
    assert_eq!(e.outcome, Outcome::Ambiguous);
    // a unit written with its word is the row's unit, as before
    let e = explain(&m, q, &[plain, "Unit 7, 1450 Example St, Exampleton, CA 95999"]);
    assert_eq!((e.outcome, e.index, e.same.clone()), (Outcome::Match, Some(0), vec![0]));
}

/// When no row is a named place or asked about, a row whose name holds every word of the caller's,
/// with words or a house number added anywhere, or whose words the caller's name holds, is asked
/// about rather than none: it may be the place. A match is never loosened.
#[test]
fn a_row_holding_the_callers_place_name_or_held_by_it_is_asked_about() {
    let m = Matcher::new();
    let terminal = [
        "Example Central Terminal - Example Line, 1 Example St, Sample City, NY",
        "1 Example Central Terminal, Sample City, NY",
        "Example Central Station, Sample City, NY",
    ];
    for q in ["Example Central Terminal", "Example Central Terminal, Sample City, NY"] {
        let e = explain(&m, q, &terminal);
        assert_eq!((e.outcome, e.same.clone(), e.reasons.clone(), e.prefer_on_read), (Outcome::Ambiguous, vec![0, 1], vec!["place_name_variant"], None), "{}", q);
        assert_eq!(m.pick(q, &terminal, Some("US")), Pick::Ambiguous(vec![0, 1]));
        assert_eq!(e.rows[2].verdict, Verdict::Different);
    }
    // a shorter name the caller's text holds
    let station = ["Exampleton Central", "Sampleville Central", "Exampleton Airport"];
    let e = explain(&m, "Exampleton Central Station", &station);
    assert_eq!((e.outcome, e.same.clone(), e.reasons.clone()), (Outcome::Ambiguous, vec![0], vec!["place_name_variant"]));
    // still another place: another town, another street than the caller's, another short code, and
    // another state with no country given
    assert_eq!(explain(&m, "Example Central Terminal, Sample City, NY", &["Example Central Terminal - Example Line, Otherton, NY"]).outcome, Outcome::None);
    assert_eq!(explain(&m, "Example Park, Oak St, Exampleton, CA", &["Example Park Ferry Terminal, Elm St, Exampleton, CA"]).outcome, Outcome::None);
    assert_eq!(explain(&m, "Example International Airport (EXA)", &["Example International Airport Hotel (EXB)"]).outcome, Outcome::None);
    assert_eq!(explain_in(&m, None, "Example Park, Exampleton, NY", &["Example Park Annex, Exampleton, TX"]).outcome, Outcome::None);
    // and a row of the very name is still taken over one that holds it
    let e = explain(&m, "Example Park, Exampleton, CA", &["Example Park Ferry Terminal, Exampleton, CA", "Example Park, 12 Sample Plaza, Exampleton, CA"]);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(1)));
}

/// The site's one row at the caller's number and street, in the caller's state, under another
/// town's name is asked about, and a read may take it when the caller gave no postcode or both give
/// the same one; rows that add only a unit the caller did not give may be taken by a read too.
#[test]
fn a_lone_row_under_another_town_or_rows_with_a_unit_are_asked_about_and_a_read_may_take_them() {
    let m = Matcher::new();
    let ask = |q: &str, rows: &[&str]| {
        let e = explain(&m, q, rows);
        (e.outcome, e.same, e.reasons, e.prefer_on_read)
    };
    let town = |prefer| (Outcome::Ambiguous, vec![0], vec!["place_unconfirmed"], prefer);
    assert_eq!(ask("10 Example St, Springfield, IL", &["10 Example St, Shelbyville, IL 62701"]), town(Some(0)));
    assert_eq!(ask("10 Example St, Springfield, IL", &["10 Example St, Shelbyville, IL"]), town(Some(0)));
    // a postcode from the caller that the row leaves out: asked, with nothing for a read to take
    assert_eq!(ask("10 Example St, Springfield, IL 62701", &["10 Example St, Shelbyville, IL"]), town(None));
    // `pick` still answers whether a row is the place
    assert_eq!(m.pick("10 Example St, Springfield, IL", &["10 Example St, Shelbyville, IL"], Some("US")), Pick::None);
    // another postcode, number, street or state, a second town, a row with no number or no street,
    // a unit, a caller with no state, or a town written with no comma after a compass word: none,
    // as before
    for (q, rows) in [
        ("10 Example St, Springfield, IL 62701", &["10 Example St, Shelbyville, IL 62702"][..]),
        ("10 Example St, Springfield, IL", &["12 Example St, Shelbyville, IL"]),
        ("100 Oak St, Springfield, IL", &["100 Oak Hill St, Springfield, IL"]),
        ("10 Example St, Springfield, IL", &["10 Example St, Shelbyville, MO"]),
        ("10 Example St, Springfield, IL", &["10 Example St, Shelbyville, IL", "10 Example St, Capital City, IL"]),
        ("10 Example St, Springfield, IL", &["Example St, Shelbyville, IL"]),
        ("10 Example St, Springfield, IL", &["Shelbyville, IL"]),
        ("10 Example St, Springfield, IL", &["10 Example St Apt 4 Shelbyville, IL"]),
        ("10 Example St, Springfield", &["10 Example St, Shelbyville, IL"]),
        ("410 Park St Northwest Washington DC 20001", &["410 Park Street Southwest Washington DC 20001"]),
    ] {
        assert_eq!(explain(&m, q, rows).outcome, Outcome::None, "{} {:?}", q, rows);
    }
    // another postal district at the same house and street, another county the row names, or a
    // compass word read into the town on either side
    assert_eq!(explain_in(&m, Some("IE"), "10 Example Street, Dublin 2, Co. Dublin", &["10 Example Street, Dublin 4, Co. Dublin"]).outcome, Outcome::None);
    assert_eq!(explain(&m, "12 Example St, Exampleton, Cook County, IL", &["12 Example St, Sampleton, Lake County, IL"]).outcome, Outcome::None);
    assert_eq!(ask("12 Example St, Exampleton, Cook County, IL", &["12 Example St, Sampleton, Cook County, IL"]), town(Some(0)));
    assert_eq!(explain(&m, "100 Main St, Springfield, IL", &["100 Main St North Springfield, IL"]).outcome, Outcome::None);
    assert_eq!(explain(&m, "100 Main St North Springfield, IL", &["100 Main St, Springfield, IL"]).outcome, Outcome::None);
    // the site's first row that adds only a unit, at the caller's place
    let unit = |same, prefer| (Outcome::Ambiguous, same, vec!["unit_not_given"], prefer);
    assert_eq!(ask("10 Example St, Springfield", &["10 Example St, Apt 4, Springfield", "11 Example St, Springfield"]), unit(vec![0], Some(0)));
    assert_eq!(ask("10 Example St, Springfield, IL", &["10 Example St, Apt 4, Springfield, IL", "10 Example St, Apt 5, Springfield, IL"]), unit(vec![0, 1], Some(0)));
    // a unit the site writes as a bare number after the street, or before the address
    assert_eq!(explain_in(&m, None, "410 Example St, Exampleton", &["410 Example Street, 7, Exampleton"]).prefer_on_read, Some(0));
    assert_eq!(ask("12 Example St, Exampleton, IL", &["U7, 12 Example St, Exampleton, IL"]), unit(vec![0], Some(0)));
    // a unit row in another town or under another postcode, or another unit for a caller who gave
    // one, is asked about with nothing to take
    assert_eq!(ask("10 Example St, Springfield, IL", &["10 Example St, Apt 4, Shelbyville, IL 62999"]), unit(vec![0], None));
    assert_eq!(ask("10 Example St, Springfield, IL 62701", &["10 Example St, Apt 4, Springfield, IL 62702"]), unit(vec![0], None));
    assert_eq!(explain(&m, "12 Example St, Unit 5, Exampleton, IL", &["Lower Level 7, 12 Example St, Exampleton, IL"]).prefer_on_read, None);
    // a unit the caller wrote in a form not read as one, after the street, in a part of its own or
    // before the address, and a row asked about for another reason beside the unit rows: nothing
    // to take
    let z = ", Exampleton, IL 62999";
    for (q, rows) in [
        (format!("12 Example St PH B{z}"), [format!("12 Example St #PHA{z}"), format!("12 Example St #PHB{z}")]),
        (format!("12 Example St, Building A Unit 1{z}"), [format!("12 Example St Unit 2{z}"), format!("12 Example St Unit 1{z}")]),
        (format!("12 Example St, Lower{z}"), [format!("12 Example St Unit 1{z}"), format!("12 Example St Unit 2{z}")]),
        (format!("PH B, 12 Example St{z}"), [format!("12 Example St Apt 1{z}"), format!("12 Example St Apt 2{z}")]),
        ("100 Main St, Springfield, IL 62701".to_string(), ["100 Main St Apt 4, Springfield, IL 62701".to_string(), "100 Main St, Springfield, IL 62702".to_string()]),
        ("10 Example St, Springfield, IL".to_string(), ["10 Example St Apt 4, Springfield, IL".to_string(), "10-14 Example St, Springfield, IL".to_string()]),
    ] {
        let e = explain(&m, &q, &[rows[0].as_str(), rows[1].as_str()]);
        assert_eq!((e.outcome, e.prefer_on_read), (Outcome::Ambiguous, None), "{} {:?}", q, rows);
    }
    // nothing for a read either: a caller's unit as a number of its own, a lone row in another
    // town that opens with what may be a unit, unit rows at two places, a row that opens with
    // another address, or a county read as a town
    for (q, rows) in [
        ("5, 10 Example St, Springfield, IL", &["10 Example St Apt 7, Springfield, IL", "10 Example St Apt 5, Springfield, IL"][..]),
        ("10 Example St, Springfield, IL, 5", &["10 Example St Apt 7, Springfield, IL", "10 Example St Apt 5, Springfield, IL"]),
        ("10 Example St, Apt 5, Springfield, IL", &["7, 10 Example St, Shelbyville, IL"]),
        ("10 Example St, Springfield, IL", &["7F, 10 Example St, Shelbyville, IL"]),
        ("10 Example St, Springfield", &["10 Example St, Apt 4, Springfield, IL", "10 Example St, Apt 4, Springfield, MO"]),
        ("12 Example St, Exampleton, IL", &["14 Example St, 12 Example St, Exampleton, IL"]),
        ("12 Example St, Exampleton, Cook County, IL", &["12 Example St, Lake County, IL"]),
        ("12 Example St, Cook County, IL", &["12 Example St, Lake County, IL"]),
        // a unit number after the ZIP code, or one that repeats the house number
        ("10 Example St, Springfield, IL 62751, 5", &["10 Example St Apt 7, Springfield, IL 62751", "10 Example St Apt 5, Springfield, IL 62751"]),
        ("10 Example St, Springfield, IL, 10", &["10 Example St Apt 7, Springfield, IL", "10 Example St Apt 10, Springfield, IL"]),
        // a row that opens with an address of its own on a street with no type
        ("12 Example St, Exampleton, IL", &["1400 Broadway, 12 Example St, Exampleton, IL"]),
        // a caller who gave a unit, and a lone row in another town that opens with a business
        ("12 Example St Apt B, Exampleton, IL", &["Lower Level 7, 12 Example St, Exampleton, IL"]),
        ("10 Example St, Springfield, IL", &["Example Cafe, 10 Example St, Shelbyville, IL"]),
        // a unit row that leaves out the caller's state, beside one at the address in another state
        ("10 Example St, Springfield, IL", &["10 Example St Apt 5, Springfield", "10 Example St Apt 7, Springfield, WI"]),
        ("10 Example St, Springfield, IL", &["Unit 5, 10 Example St, Springfield", "Unit 7, 10 Example St, Springfield, WI"]),
        ("10 Example St, Springfield, IL", &["10 Example St Apt 5, Springfield", "10 Example St, Springfield, WI"]),
    ] {
        assert_eq!(explain(&m, q, rows).prefer_on_read, None, "{} {:?}", q, rows);
    }
    // a row that opens with another address written as the caller writes its own, name first
    for q in ["Beispielstraße 12, 10115 Berlin", "Beispielstraße 12 10115 Berlin"] {
        assert_eq!(explain_in(&m, Some("DE"), q, &["Hauptstraße 14, Beispielstraße 12, 10115 Berlin"]).prefer_on_read, None, "{}", q);
    }
    // the same unit rows in the caller's state, or with no state in either: a read may take the first
    assert_eq!(ask("10 Example St, Springfield, IL", &["10 Example St Apt 5, Springfield", "10 Example St Apt 7, Springfield, IL"]), unit(vec![0, 1], Some(0)));
    assert_eq!(ask("10 Example St, Springfield, IL", &["10 Example St Apt 5, Springfield", "10 Example St Apt 7, Springfield"]), unit(vec![0, 1], Some(0)));
    // another district of the caller's own town is not another town
    assert_eq!(explain(&m, "10 Example St, Downtown, Springfield, IL", &["10 Example St, Uptown, Springfield, IL"]).outcome, Outcome::None);
    assert_eq!(explain_in(&m, Some("BR"), "Rua Exemplo 10, Centro, São Paulo, SP", &["Rua Exemplo 10, Mooca, São Paulo, SP"]).outcome, Outcome::None);
}

#[test]
fn words_after_a_korean_roads_house_number_name_its_building() {
    let m = Matcher::new();
    let q = "서울특별시 예제구 예제로 12";
    assert_eq!(explain_in(&m, Some("KR"), q, &["서울 예제구 예제로 12 예제타워"]).outcome, Outcome::Match);
    assert_eq!(explain_in(&m, Some("KR"), "서울 예제구 예제로 12 예제타워", &["서울 예제구 예제로 12"]).outcome, Outcome::Match);
    // another number, or words that may be a unit, are still not the caller's place
    assert_eq!(explain_in(&m, Some("KR"), q, &["서울 예제구 예제로 120 예제타워"]).outcome, Outcome::None);
    assert_eq!(explain_in(&m, Some("KR"), q, &["서울 예제구 예제로 12 예제타워 1201"]).outcome, Outcome::None);
    // only the building's own part is read as its name: a town written after it is still a town
    assert_eq!(explain_in(&m, Some("KR"), "예제시 남구 예제로 12", &["남구 예제로 12 예제빌딩, 다른시"]).outcome, Outcome::None);
    // with no country given too, a numbered side road is another road, with or without a building
    for row in ["서울 예제구 예제로5길 12", "서울 예제구 예제로5길 12 예제타워", "서울 예제구 예제로1418번길 12 예제타워"] {
        assert_eq!(explain_in(&m, None, "서울 예제구 예제로 12", &[row]).outcome, Outcome::None, "{}", row);
    }
    assert_eq!(explain_in(&m, None, "서울 예제구 예제로5길 12", &["서울 예제구 예제로5길 12 예제타워"]).outcome, Outcome::Match);
    // the building is not the town when the road is written first
    assert_eq!(explain_in(&m, None, "예제로5길 12 예제타워, 예제구", &["예제로5길 12, 예제구"]).outcome, Outcome::Match);
}

/// A place's name typed alone is not a row whose first part adds a word to it, even where the
/// row's area has no house number and the words read as the caller's town and another: an
/// interchange named after an airport, or a station of the name on another line in another province.
#[test]
fn a_named_place_typed_alone_is_not_a_row_that_adds_a_word_to_its_name() {
    let m = Matcher::new();
    assert_eq!(explain_in(&m, Some("KR"), "예제공항", &["예제공항IC, 경기 예제시 예제읍 전호리"]).outcome, Outcome::None);
    assert_eq!(explain_in(&m, Some("KR"), "예제입구", &["예제입구IC, 경기 예제시 예제읍 전호리"]).outcome, Outcome::None);
    let e = explain_in(&m, Some("KR"), "예제역", &["예제역 1호선, 충남 서천군 다른면 현암리"]);
    assert_eq!((e.outcome, e.reasons.clone()), (Outcome::Ambiguous, vec!["place_name_variant"]));
    let rows = ["예제역 1호선, 경기 예제시 예제구 예제역로 160", "예제역 2호선, 경기 예제시 예제구 예제역로 160", "예제역 장항선, 충남 서천군 다른면 현암리", "예제상점, 경기 예제시 예제구 예제역로 160"];
    let e = explain_in(&m, Some("KR"), "예제역", &rows);
    assert_eq!((e.outcome, e.same.clone()), (Outcome::Ambiguous, vec![0, 1, 2]));
    // the row of the very name is still taken, with or without a house number
    let e = explain_in(&m, Some("KR"), "예제공항", &["예제공항IC, 경기 예제시 예제읍 전호리", "예제공항, 서울 강서구 하늘길 112"]);
    assert_eq!((e.outcome, e.index), (Outcome::Match, Some(1)));
    assert_eq!(explain_in(&m, Some("KR"), "예제공항", &["예제공항, 경기 예제시 예제읍 전호리"]).outcome, Outcome::Match);
    // a ward or town typed alone is still its row written after its city or county, and a city or
    // ward typed alone a row in one of its wards or neighbourhoods
    for (cc, q, row) in [("JP", "港北区", "神奈川県横浜市港北区, 日本"), ("JP", "例町", "例県例郡例町"), ("CN", "天河区", "广州市天河区"), ("JP", "札幌", "札幌市中央区, 北海道, 日本"), ("JP", "大阪市", "大阪府大阪市北区, 日本"), ("CN", "广州", "广州市天河区"), ("JP", "新宿", "東京都新宿区西新宿")] {
        assert_eq!(explain_in(&m, Some(cc), q, &[row]).outcome, Outcome::Match, "{}", row);
    }
}
