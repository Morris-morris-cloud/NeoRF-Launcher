use crate::brand;

pub fn neorf_probe() -> String {
    format!("{} ready, {}", brand::NEORF_CORE_NAME, brand::NEORF_VERSION)
}

pub fn neorf_core_version() -> String {
    brand::NEORF_VERSION.to_owned()
}

pub fn neorf_platform_info() -> Vec<(String, String)> {
    use crate::foundation::os::{NeoRFArch, NeoRFPlatform};
    vec![
        (
            "platform".to_owned(),
            format!("{:?}", NeoRFPlatform::current()),
        ),
        ("arch".to_owned(), format!("{:?}", NeoRFArch::current())),
    ]
}
