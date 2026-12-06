#[test]
fn lib_builds() {
    assert_eq!(y2_updater::APP_NAME, "TEKNAL STUDIO Y2 Updater");
}

/// The one web page the app ever opens, and only when the user asks.
#[test]
fn the_tip_page_is_teknals_ko_fi() {
    assert_eq!(y2_updater::commands::TIP_PAGE, "https://ko-fi.com/teknal");
}
