//! Port of `VideoAdaptersCodeTest.php` and `ChineseProvidersTest.php`.

mod common;

use common::{page, public_embed, routes};
use embed::Extractor;
use laravel::testing::prelude::*;
use serde_json::json;

async fn get(url: &str) -> Extractor {
    public_embed().get(url).await.unwrap()
}

fn code(info: &Extractor) -> String {
    info.code()
        .map(|code| code.html.clone())
        .unwrap_or_else(|| panic!("{} has no code", info.url()))
}

#[laravel::test(app = common::create)]
async fn an_hls_open_graph_video_has_no_iframe(app: Application) {
    let _ = &app;
    let _http = routes(
        &[(
            "/",
            &page(r#"<meta property="og:video" content="https://media.public.test/clip/playlist.m3u8">"#),
        )],
        404,
    );

    assert!(get("http://public.test/").await.code().is_none());
}

#[laravel::test(app = common::create)]
async fn an_hls_open_graph_video_type_has_no_iframe(app: Application) {
    let _ = &app;
    let head = r#"<meta property="og:video" content="https://media.public.test/clip/stream"><meta property="og:video:type" content="application/x-mpegURL">"#;
    let _http = routes(&[("/", &page(head))], 404);

    assert!(get("http://public.test/").await.code().is_none());
}

#[laravel::test(app = common::create)]
async fn another_open_graph_video_still_builds_an_iframe(app: Application) {
    let _ = &app;
    let _http = routes(
        &[(
            "/",
            &page(r#"<meta property="og:video" content="https://player.public.test/embed/1">"#),
        )],
        404,
    );

    assert!(code(&get("http://public.test/").await).contains(r#"<iframe src="https://player.public.test/embed/1""#));
}

#[laravel::test(app = common::create)]
async fn a_kick_channel_builds_a_player_iframe(app: Application) {
    let _ = &app;
    let _http = routes(&[("/xqc", &page(""))], 404);

    let info = get("https://kick.com/xqc").await;
    let code = info.code().unwrap();

    assert_eq!(
        code.html,
        r#"<iframe src="https://player.kick.com/xqc" frameborder="0" allowfullscreen="true" scrolling="no" width="640" height="360"></iframe>"#
    );
    assert_eq!((code.width, code.height), (Some(640), Some(360)));
}

#[laravel::test(app = common::create)]
async fn a_kick_clip_has_no_hls_iframe(app: Application) {
    let _ = &app;
    let head = r#"<meta property="og:video" content="https://clips.kick.com/clips/8d/clip_01ABC/playlist.m3u8">"#;
    let _http = routes(&[("/xqc/clips/clip_01ABC", &page(head))], 404);

    assert!(get("https://kick.com/xqc/clips/clip_01ABC").await.code().is_none());
}

#[laravel::test(app = common::create)]
async fn a_kick_video_reads_the_api(app: Application) {
    let _ = &app;
    let uuid = "4aeefefc-cd67-413e-8107-14327b21f5a3";
    let video = json!({
        "uuid": uuid,
        "livestream": {
            "session_title": "Stream title",
            "thumbnail": null,
            "channel": { "slug": "xqc", "user": { "username": "xQc" } },
        },
    })
    .to_string();
    let videos = json!([
        { "video": { "uuid": "other" }, "thumbnail": { "src": "https://images.kick.com/other.webp" } },
        { "video": { "uuid": uuid }, "thumbnail": { "src": "https://images.kick.com/720.webp" } },
    ])
    .to_string();
    let _http = routes(
        &[
            (&format!("/xqc/videos/{uuid}"), &page("")),
            (&format!("/api/v1/video/{uuid}"), &video),
            ("/api/v2/channels/xqc/videos", &videos),
        ],
        404,
    );

    let info = get(&format!("https://kick.com/xqc/videos/{uuid}")).await;

    assert_eq!(info.title(), Some("Stream title"));
    assert_eq!(info.author_name(), Some("xQc"));
    assert_eq!(
        info.image().map(|url| url.as_str()),
        Some("https://images.kick.com/720.webp")
    );
    assert!(info.code().is_none());
}

#[laravel::test(app = common::create)]
async fn a_twitch_video_iframe_uses_the_video_parameter(app: Application) {
    let _ = &app;
    let _http = routes(&[("/videos/72749628", &page(""))], 404);

    let info = public_embed()
        .setting("twitch:parent", "example.com")
        .get("https://www.twitch.tv/videos/72749628")
        .await
        .unwrap();

    assert!(
        code(&info)
            .contains(r#"src="https://player.twitch.tv/?autoplay=false&amp;video=v72749628&amp;parent=example.com""#)
    );
}

#[laravel::test(app = common::create)]
async fn a_twitch_clip_iframe_has_the_parent(app: Application) {
    let _ = &app;
    let expected = r#"src="https://clips.twitch.tv/embed?clip=IncredulousAbstemiousFennelImGlitch&amp;parent=example.com&amp;autoplay=false""#;
    let _http = routes(
        &[
            ("/IncredulousAbstemiousFennelImGlitch", &page("")),
            ("/twitchdev/clip/IncredulousAbstemiousFennelImGlitch", &page("")),
        ],
        404,
    );
    let embed = public_embed().setting("twitch:parent", "example.com");

    for url in [
        "https://clips.twitch.tv/IncredulousAbstemiousFennelImGlitch",
        "https://www.twitch.tv/twitchdev/clip/IncredulousAbstemiousFennelImGlitch",
    ] {
        assert!(code(&embed.get(url).await.unwrap()).contains(expected), "{url}");
    }
}

#[laravel::test(app = common::create)]
async fn a_twitch_clip_without_parent_has_no_code(app: Application) {
    let _ = &app;
    let _http = routes(
        &[("/twitchdev/clip/IncredulousAbstemiousFennelImGlitch", &page(""))],
        404,
    );

    assert!(
        get("https://www.twitch.tv/twitchdev/clip/IncredulousAbstemiousFennelImGlitch")
            .await
            .code()
            .is_none()
    );
}

const BILIBILI_ERROR: &str = r#"<!DOCTYPE html><html><head><title>出错啦! - bilibili.com</title><meta name="description" content="bilibili是国内知名的视频弹幕网站"></head><body></body></html>"#;
const BILIBILI_MISSING: &str = r#"<!DOCTYPE html><html><head><title>视频去哪了呢？_哔哩哔哩_bilibili</title><meta name="description" content="{$0}, 视频播放量 undefined"></head><body></body></html>"#;

#[laravel::test(app = common::create)]
async fn a_bilibili_bvid_builds_a_player_iframe(app: Application) {
    let _ = &app;
    let _http = routes(&[("/video/BV1GJ411x7h7", BILIBILI_ERROR)], 403);

    let info = get("https://www.bilibili.com/video/BV1GJ411x7h7/?spm_id_from=333.1007").await;
    let code = info.code().unwrap();

    assert_eq!(
        code.html,
        r#"<iframe src="https://player.bilibili.com/player.html?bvid=BV1GJ411x7h7&amp;autoplay=0" frameborder="0" allowfullscreen="true" scrolling="no" width="640" height="360"></iframe>"#
    );
    assert_eq!((code.width, code.height), (Some(640), Some(360)));
}

#[laravel::test(app = common::create)]
async fn a_bilibili_aid_builds_a_player_iframe(app: Application) {
    let _ = &app;
    let _http = routes(&[("/video/av170001", BILIBILI_ERROR)], 403);

    assert!(
        code(&get("https://www.bilibili.com/video/av170001").await).contains("player.html?aid=170001&amp;autoplay=0")
    );
}

#[laravel::test(app = common::create)]
async fn the_bilibili_error_page_has_no_metadata(app: Application) {
    let _ = &app;
    for body in [BILIBILI_ERROR, BILIBILI_MISSING] {
        let _http = routes(&[("/video/BV1GJ411x7h7", body)], 403);

        let info = get("https://www.bilibili.com/video/BV1GJ411x7h7").await;

        assert_eq!(info.title(), None);
        assert_eq!(info.description(), None);
        assert!(info.image().is_none());
        assert!(info.code().is_some());
    }
}

#[laravel::test(app = common::create)]
async fn the_bilibili_template_description_is_discarded(app: Application) {
    let _ = &app;
    let _http = routes(
        &[(
            "/video/BV1GJ411x7h7",
            &page(r#"<meta name="description" content="{$0}, 视频播放量 undefined">"#),
        )],
        403,
    );

    let info = get("https://www.bilibili.com/video/BV1GJ411x7h7").await;

    assert_eq!(info.title(), Some("Page title"));
    assert_eq!(info.description(), None);
}

#[laravel::test(app = common::create)]
async fn a_bilibili_video_page_keeps_the_metadata(app: Application) {
    let _ = &app;
    let head = r#"<meta property="og:title" content="Video title"><meta property="og:image" content="https://i0.hdslb.com/bfs/archive/cover.jpg">"#;
    let _http = routes(&[("/video/BV1GJ411x7h7", &page(head))], 403);

    let info = get("https://www.bilibili.com/video/BV1GJ411x7h7").await;

    assert_eq!(info.title(), Some("Video title"));
    assert_eq!(
        info.image().map(|url| url.as_str()),
        Some("https://i0.hdslb.com/bfs/archive/cover.jpg")
    );
}

#[laravel::test(app = common::create)]
async fn pages_without_a_video_have_no_player(app: Application) {
    let _ = &app;
    let _http = routes(&[("/", &page(""))], 403);

    for url in [
        "https://www.bilibili.com/",
        "https://www.tudou.com/",
        "https://music.163.com/",
    ] {
        assert!(get(url).await.code().is_none(), "{url}");
    }
}

const YOUKU: &str = r#"<iframe src="https://player.youku.com/embed/XNTk1MTU4MDQ0OA%3D%3D" frameborder="0" allowfullscreen="true" scrolling="no" width="640" height="360"></iframe>"#;

#[laravel::test(app = common::create)]
async fn youku_builds_a_player_iframe(app: Application) {
    let _ = &app;
    let _http = routes(&[("/v_show/id_XNTk1MTU4MDQ0OA==.html", &page(""))], 403);

    let info = get("https://v.youku.com/v_show/id_XNTk1MTU4MDQ0OA==.html?spm=a2hja.12701474").await;
    let code = info.code().unwrap();

    assert_eq!(code.html, YOUKU);
    assert_eq!((code.width, code.height), (Some(640), Some(360)));
}

#[laravel::test(app = common::create)]
async fn a_blocked_youku_request_still_has_a_player(app: Application) {
    let _ = &app;
    let _http = routes(&[], 403);

    assert!(
        code(&get("https://v.youku.com/v_show/id_XNTk1MTU4MDQ0OA==.html").await).contains("player.youku.com/embed/")
    );
}

#[laravel::test(app = common::create)]
async fn tudou_builds_a_player_iframe(app: Application) {
    let _ = &app;
    let _http = routes(&[("/v_show/id_XNjU2OTUwNzk2MA==.html", &page(""))], 403);
    let expected = YOUKU.replace("XNTk1MTU4MDQ0OA", "XNjU2OTUwNzk2MA");

    for url in [
        "https://play.tudou.com/v_show/id_XNjU2OTUwNzk2MA==.html",
        "https://www.tudou.com/v_show/id_XNjU2OTUwNzk2MA==.html",
    ] {
        let info = get(url).await;
        let code = info.code().unwrap();

        assert_eq!(code.html, expected, "{url}");
        assert_eq!((code.width, code.height), (Some(640), Some(360)));
    }
}

#[laravel::test(app = common::create)]
async fn net_ease_builds_a_player_iframe(app: Application) {
    let _ = &app;
    let _http = routes(
        &[("/song", &page("")), ("/album", &page("")), ("/playlist", &page(""))],
        403,
    );

    for (url, kind, id) in [
        ("https://music.163.com/song?id=186016", 2, "186016"),
        ("https://music.163.com/#/song?id=186016", 2, "186016"),
        ("https://music.163.com/#/album?id=18905", 1, "18905"),
        ("https://music.163.com/#/playlist?id=3778678", 0, "3778678"),
        ("https://music.163.com/#/m/song?id=186016", 2, "186016"),
    ] {
        let info = get(url).await;
        let code = info.code().unwrap();

        assert_eq!(
            code.html,
            format!(
                r#"<iframe src="https://music.163.com/outchain/player?type={kind}&amp;id={id}&amp;auto=0&amp;height=66" frameborder="0" scrolling="no" width="330" height="86"></iframe>"#
            ),
            "{url}"
        );
        assert_eq!((code.width, code.height), (Some(330), Some(86)));
    }
}

#[laravel::test(app = common::create)]
async fn the_net_ease_fragment_route_is_requested_as_a_path(app: Application) {
    let _ = &app;
    let http = routes(&[("/song", &page(""))], 403);

    let info = get("https://music.163.com/#/song?id=186016").await;

    let urls: Vec<String> = http.sent().iter().map(|request| request.url().to_owned()).collect();
    assert_eq!(urls, ["https://music.163.com/song?id=186016"]);
    assert_eq!(info.url().as_str(), "https://music.163.com/song?id=186016");
}

#[laravel::test(app = common::create)]
async fn the_net_ease_author_comes_from_the_description(app: Application) {
    let _ = &app;
    let _http = routes(
        &[(
            "/song",
            &page(r#"<meta name="description" content="晴天，由 周杰伦 演唱，收录于《叶惠美》专辑中。">"#),
        )],
        403,
    );

    assert_eq!(
        get("https://music.163.com/song?id=186016").await.author_name(),
        Some("周杰伦")
    );
}

#[laravel::test(app = common::create)]
async fn a_net_ease_mv_gets_metadata_only(app: Application) {
    let _ = &app;

    for url in [
        "https://music.163.com/mv?id=5436712",
        "https://music.163.com/#/mv?id=5436712",
    ] {
        let http = routes(
            &[("/mv", &page(r#"<meta property="og:title" content="广岛之恋">"#))],
            403,
        );

        let info = get(url).await;

        let urls: Vec<String> = http.sent().iter().map(|request| request.url().to_owned()).collect();
        assert_eq!(urls, ["https://music.163.com/mv?id=5436712"]);
        assert_eq!(info.title(), Some("广岛之恋"));
        assert!(info.code().is_none());
    }
}

const TENCENT: &str = "<!DOCTYPE html><html><head><title>腾讯视频</title></head><body></body></html>";

#[laravel::test(app = common::create)]
async fn tencent_video_builds_a_player_iframe(app: Application) {
    let _ = &app;

    for (url, path) in [
        (
            "https://v.qq.com/x/cover/mzc002001bk7moh/w41029n1rrv.html",
            "/x/cover/mzc002001bk7moh/w41029n1rrv.html",
        ),
        ("https://v.qq.com/x/page/w41029n1rrv.html", "/x/page/w41029n1rrv.html"),
        (
            "https://v.qq.com/x/cover/mzc002001bk7moh.html?vid=w41029n1rrv",
            "/x/cover/mzc002001bk7moh.html",
        ),
    ] {
        let _http = routes(&[(path, TENCENT)], 403);

        let info = get(url).await;
        let code = info.code().unwrap();

        assert_eq!(
            code.html,
            r#"<iframe src="https://v.qq.com/txp/iframe/player.html?vid=w41029n1rrv" frameborder="0" allowfullscreen="true" scrolling="no" width="640" height="360"></iframe>"#,
            "{url}"
        );
        assert_eq!((code.width, code.height), (Some(640), Some(360)));
    }
}

#[laravel::test(app = common::create)]
async fn a_tencent_video_cover_without_vid_has_no_iframe(app: Application) {
    let _ = &app;
    let _http = routes(&[("/x/cover/mzc002001bk7moh.html", TENCENT)], 403);

    assert!(
        get("https://v.qq.com/x/cover/mzc002001bk7moh.html")
            .await
            .code()
            .is_none()
    );
}
