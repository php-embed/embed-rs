//! The pages of the PHP `PagesTest`, answered by its recordings and compared with its
//! expected values.

mod common;

use std::collections::BTreeMap;

use common::{create, embed, expected, fake_recordings};
use embed::Extractor;
use laravel::testing::prelude::*;
use serde_json::{Map, Value, json};
use url::Url;

const URLS: &[&str] = &[
    "https://www.abanca.com/gl",
    "https://animoto.com/play/GjsJ1gu0WDRfr4pGw12xZQ",
    "http://live.amcharts.com/czNjJ",
    "https://www.aol.com/video/view/pile-of-recovering-foster-kittens-is-purrfect/595fe75985eb42109b69bedb/",
    "http://jeanjean.bandcamp.com/track/coquin-l-l-phant",
    "http://codepen.io/Zhouzi/pen/JoRazP",
    "http://www.dailymotion.com/video/xy0wd",
    "http://www.deviantart.com/art/Misty-510056679",
    "http://pachunka.deviantart.com/art/Cope-145564099",
    "http://www.hookem.com/story/texas-shortstop-joe-baker-arrested-public-intoxication/",
    "http://i.imgur.com/X6rkCc5.jpg",
    "https://infogr.am/7743c36a-f3ca-4465-9a80-a8abbd5d8dc4",
    "http://output.jsbin.com/vonesu/10",
    "http://jsfiddle.net/zhm5rjnz/",
    "https://www.kickstarter.com/projects/1452363698/good-seed-craft-veggie-burgers",
    "http://www.23hq.com/Zzleeper/photo/16600737",
    "https://500px.com/photo/138251239/taganay-park-by-daniel-kordan",
    "https://pastebin.com/d4biUtRm",
    "http://media.photobucket.com/user/Ignwar/media/Album%20Deserts/MoonriseMonumentValleyUtah.jpg.html?filters[term]=sunsets&filters[primary]=images",
    "http://www.politico.com/story/2013/12/presidents-barack-obama-george-w-bush-second-term-101314.html",
    "http://polldaddy.com/poll/7012505/",
    "https://www.reddit.com/r/investing/comments/7pfpeq/buffett_on_cyrptocurrencies_i_can_say_almost_with/",
    "http://www.scribd.com/doc/110799637/Synthesis-of-Knowledge-Effects-of-Fire-and-Thinning-Treatments-on-Understory-Vegetation-in-Dry-U-S-Forests",
    "http://www.spreaker.com/user/angelclark/angel-clark-ice-cream-tocos",
    "http://www.ted.com/talks/george_monbiot_for_more_wonder_rewild_the_world?language=en#t-689901",
    "http://he-who-photographs-rather-ok.tumblr.com/post/165326273724",
    "http://www.ustream.tv/channel/red-shoes-billiards-60803-camera-1",
    "http://www.viddler.com/v/bdce8c7",
    "http://www.wired.com/?p=2064839",
    "https://www.itmedia.co.jp/news/articles/2410/28/news159.html",
    "https://4pda.to/2022/12/04/406834/sostoyalsya_reliz_clown_of_duty_parodii_na_call_of_duty/",
    "https://www.bilibili.com/video/BV1GJ411x7h7",
    "https://v.youku.com/v_show/id_XNTk1MTU4MDQ0OA==.html",
    "https://play.tudou.com/v_show/id_XNjU2OTUwNzk2MA==.html",
    "https://music.163.com/song?id=186016",
    "https://music.163.com/#/album?id=18905",
    "https://v.qq.com/x/cover/mzc002001bk7moh/w41029n1rrv.html",
    "https://drive.google.com/file/d/1sF_h2x3lULc-fV4FK9FRCnnF60XkXuz2/view",
    // The other tests of PagesTest.
    "https://cdn2.thecatapi.com/images/cjd.jpg",
    "https://www.soundhelix.com/examples/mp3/SoundHelix-Song-1.mp3",
    "http://commondatastorage.googleapis.com/gtv-videos-bucket/sample/BigBuckBunny.mp4",
    "http://snipplr.com/view/72914/better-html-5-basic-starter-template",
    "https://imageshack.com/i/ip7wO0v7j",
    "https://ideone.com/Whjntg",
    "http://play.cadenaser.com/audio/001RD010000004275766/",
    "http://slides.com/alexwalker/responsive-svg/",
    "https://archive.org/details/dn2015-0220_vid",
    "https://archive.org/details/librivoxaudio",
    "http://instagram.com/p/ySl7G9tO_q/",
    "https://www.meetup.com/es/GPUL-Labs/events/248885422/",
    "https://www.pinterest.com/pin/106890191127977979/",
    "https://en.wikipedia.org/wiki/Albert_Einstein",
    "https://vimeo.com/235352744",
    "http://wordpress.tv/2013/09/06/dave-ross-optimize-image-files-like-a-pro/",
    "https://www.flickr.com/photos/desescribir/sets/72157650686499888",
    "https://www.flickr.com/photos/desescribir",
    "https://www.facebook.com/permalink.php?story_fbid=827163017327807&id=149460691764713",
    "https://www.facebook.com/acolono/videos/10154107990797381/",
    "https://gist.github.com/oscarotero/7749998",
    "https://github.com/benbalter/dc-wifi-social/blob/master/bars.geojson",
    "https://github.com/skalnik/secret-bear-clip/blob/master/stl/clip.stl",
    "https://github.com/oscarotero/Embed/blob/master/composer.json",
    "https://www.google.es/maps/place/Tordoia,+A+Coru%C3%B1a/@43.0871207,-8.5710004,12z/data=!3m1!4b1!4m2!3m1!1s0xd2ef4006f1ef489:0x404f58273ca55a0",
    "https://drive.google.com/file/d/0B2rwN8wAbVSWbmFJdUdnV2VSTTg/view",
    "https://calendar.google.com/calendar/embed?src=spain__es%40holiday.calendar.google.com&ctz=Europe/Madrid",
    "https://soundcloud.com/zedsdead/zeds-dead-twin-shadow-lost-you-feat-dangelo-lacy",
    "https://soundcloud.com/bruceneilmusic",
    "https://soundcloud.com/ididthat-1/lowe-ct-cape-times-world-cup",
    "https://open.spotify.com/album/7s66wU1XJ2NsUuWM2NKiUV",
    "https://play.spotify.com/album/7s66wU1XJ2NsUuWM2NKiUV",
    "https://www.twitch.tv/videos/72749628",
    "https://www.twitch.tv/videos/106400740",
    "https://www.twitch.tv/twit",
    "https://clips.twitch.tv/IncredulousAbstemiousFennelImGlitch",
    "https://kick.com/xqc",
    "https://kick.com/xqc/videos/4aeefefc-cd67-413e-8107-14327b21f5a3",
    "https://kick.com/xqc/clips/clip_01M5YVZS3AF6NPDY1RMFXKRSWK",
    "https://twitter.com/pepephone/status/436461658601713664",
    "https://t.co/4DK3Jc2BTt",
    "https://www.tiktok.com/@a3noticias/video/6806030056956251397",
    "http://www.youtube.com/watch?v=eiHXASgRTcA",
    "http://youtu.be/eiHXASgRTcA",
    "https://www.youtube.com/playlist?list=PL4qTakKkQATKOyZPJG_cAMnRtF7fAIdST",
    "https://www.youtube.com/channel/UCuZeHD5SGecQomz2pVDHGzg",
    "https://www.bbc.co.uk/news/uk-54222286",
    "https://fosstodon.org/@AkaSci/117514634840174369",
    "https://hachyderm.io/@briancmoses/117514657412674435",
];

/// Fields where html5ever (the HTML5 parser of browsers) and libxml (the HTML4 parser of PHP)
/// read the same page in a different way, or where `encoding_rs` decodes a character in a
/// different way than `mbstring`. They are documented in the README.
const KNOWN_DIFFERENCES: &[(&str, &[&str])] = &[
    // A second `<html lang="en">` after some scripts: HTML5 copies its attributes to the
    // root element, libxml ignores it.
    (
        "http://he-who-photographs-rather-ok.tumblr.com/post/165326273724",
        &["language"],
    ),
    // Shift_JIS 0x8160 is U+FF5E for WHATWG (encoding_rs) and U+301C for mbstring.
    (
        "https://www.itmedia.co.jp/news/articles/2410/28/news159.html",
        &["allLinkedData", "description", "linkedData"],
    ),
    // The oEmbed `<link>` and the JSON-LD are at 426 KB into a 457 KB `<body>`: libxml loses
    // them and PHP asks the provider endpoint instead.
    (
        "https://www.pinterest.com/pin/106890191127977979/",
        &[
            "allLinkedData",
            "authorName",
            "authorUrl",
            "code",
            "description",
            "image",
            "linkedData",
            "oEmbed",
            "title",
        ],
    ),
];

fn is_known(url: &str, field: &str) -> bool {
    KNOWN_DIFFERENCES
        .iter()
        .any(|(known, fields)| *known == url && fields.contains(&field))
}

/// The values of an extractor, shaped like the PHP `PagesTestCase::getData()`.
fn data(info: &Extractor) -> Map<String, Value> {
    let mut data = Map::new();
    let json = info.to_json();

    for name in embed::PROPERTIES {
        let camel = camel(name);
        let value = match name {
            "published_time" => json!(
                info.published_time()
                    .map(|time| time.strftime("%Y-%m-%d %H:%M:%S").to_string())
            ),
            _ => json[name].clone(),
        };
        data.insert(camel, value);
    }

    data.insert("linkedData".to_owned(), info.linked_data().all().clone());
    data.insert("oEmbed".to_owned(), Value::Object(info.oembed().all().clone()));
    if info.has_api() {
        data.insert("api".to_owned(), info.api().all().clone());
    }
    data.insert(
        "allLinkedData".to_owned(),
        Value::Array(info.linked_data().get_all().to_vec()),
    );

    data
}

fn camel(name: &str) -> String {
    let mut camel = String::new();
    let mut upper = false;

    for character in name.chars() {
        if character == '_' {
            upper = true;
        } else if upper {
            camel.push(character.to_ascii_uppercase());
            upper = false;
        } else {
            camel.push(character);
        }
    }

    camel
}

/// Normalize the differences that come from PHP itself, not from Embed: empty maps and lists
/// are the same PHP array, numbers have one type, and `https://host` is `https://host/`.
fn normalize(value: &Value) -> Value {
    match value {
        Value::Object(map) if map.is_empty() => json!([]),
        Value::Object(map) => Value::Object(map.iter().map(|(key, value)| (key.clone(), normalize(value))).collect()),
        Value::Array(items) => Value::Array(items.iter().map(normalize).collect()),
        Value::Number(number) => json!(number.as_f64()),
        Value::String(text) if text.starts_with("http") => match Url::parse(text) {
            Ok(url) => Value::String(url.to_string()),
            Err(_) => value.clone(),
        },
        _ => value.clone(),
    }
}

fn differences(expected: &Value, actual: &Map<String, Value>) -> BTreeMap<String, (Value, Value)> {
    let mut differences = BTreeMap::new();

    for (key, value) in expected.as_object().into_iter().flatten() {
        let mine = actual.get(key).cloned().unwrap_or(Value::Null);
        let (left, right) = (normalize(value), normalize(&mine));

        if left == right {
            continue;
        }

        // A date in the path keeps PHP's time of day of when the snapshot was made.
        if key == "publishedTime"
            && let (Some(left), Some(right)) = (value.as_str(), mine.as_str())
            && left.get(..10) == right.get(..10)
            && right.ends_with("00:00:00")
        {
            continue;
        }

        differences.insert(key.clone(), (value.clone(), mine));
    }

    differences
}

#[laravel::test(app = create)]
async fn pages_match_the_php_snapshots(app: Application) {
    let _ = &app;
    let (http, misses) = fake_recordings();
    let embed = embed();

    let mut report = Vec::new();
    let mut unexpected = Vec::new();
    let mut exact = 0;
    let mut fields = 0;
    let mut matching_fields = 0;

    for url in URLS {
        let info = match embed.get(url).await {
            Ok(info) => info,
            Err(error) => {
                unexpected.push(format!("{url}: error {error}"));
                continue;
            }
        };

        let Some(expected) = expected(info.request_uri()) else {
            unexpected.push(format!("{url}: no snapshot for {}", info.request_uri()));
            continue;
        };

        let differences = differences(&expected, &data(&info));
        let total = expected.as_object().map_or(0, Map::len);
        fields += total;
        matching_fields += total - differences.len();

        if differences.is_empty() {
            exact += 1;
            continue;
        }

        for (key, (left, right)) in differences {
            if !is_known(url, &key) {
                unexpected.push(format!("{url} [{key}]"));
            }
            let left = serde_json::to_string(&left).unwrap();
            let right = serde_json::to_string(&right).unwrap();
            report.push(format!(
                "{url} [{key}]\n    php:  {}\n    rust: {}",
                cut(&left),
                cut(&right)
            ));
        }
    }

    drop(http);

    let summary = format!(
        "{exact}/{} pages identical, {matching_fields}/{fields} fields identical, {} requests without recording",
        URLS.len(),
        misses.lock().unwrap().len()
    );

    println!("{summary}\n{}", report.join("\n"));
    if std::env::var("EMBED_SHOW_MISSES").is_ok() {
        println!("{:#?}", misses.lock().unwrap());
    }

    assert!(
        unexpected.is_empty(),
        "unexpected differences with PHP:\n{}",
        unexpected.join("\n")
    );
}

fn cut(text: &str) -> String {
    if text.chars().count() > 300 {
        text.chars().take(300).collect::<String>() + "…"
    } else {
        text.to_owned()
    }
}
