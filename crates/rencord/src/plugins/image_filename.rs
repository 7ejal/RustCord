use crate::{hooks::HookMask, Cx, Plugin, PluginMeta, SettingDef};

pub struct ImageFilename;

impl Plugin for ImageFilename {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: "ImageFilename",
            name: "ImageFilename",
            description: "Shows the file name or URL when hovering over an image.",
            authors: &["RustCord", "Ven"],
            vencord_equivalent: Some("ImageFilename"),
            default_enabled: false,
        }
    }

    fn hook_mask(&self) -> HookMask {
        HookMask::IMAGE_TOOLTIP
    }

    fn settings(&self) -> Vec<SettingDef> {
        vec![SettingDef::bool(
            "showFullUrl",
            "Show full URL",
            "Show the image URL instead of the file name. GIF hosting links always show the URL.",
            false,
        )]
    }

    fn image_tooltip(&self, cx: &Cx, source: &str) -> Option<String> {
        let url = url::Url::parse(source).ok()?;
        if !matches!(url.scheme(), "https" | "http") {
            return None;
        }
        let host = url.host_str()?;
        let gif_host = ["tenor.com", "giphy.com", "imgur.com"]
            .iter()
            .any(|domain| {
                host == *domain
                    || host
                        .strip_suffix(*domain)
                        .is_some_and(|prefix| prefix.ends_with('.'))
            });
        let filename = url.path_segments()?.next_back()?;
        let is_image = filename.rsplit_once('.').is_some_and(|(_, extension)| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif"
            )
        });
        if gif_host || (is_image && cx.settings.bool("showFullUrl")) {
            Some(source.to_owned())
        } else if is_image {
            Some(filename.to_owned())
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Rencord, SettingValue};

    #[test]
    fn image_tooltips_follow_activation_and_setting() {
        let mut sdk = Rencord::load_with(None, vec![Box::new(super::ImageFilename)]);
        let image = "https://example.org/images/Cat.PNG?size=32";
        let gif = "https://media.tenor.com/cat";
        assert_eq!(sdk.image_tooltip(image), None);
        sdk.set_enabled(0, true).unwrap();
        assert_eq!(sdk.image_tooltip(image).as_deref(), Some("Cat.PNG"));
        assert_eq!(sdk.image_tooltip(gif).as_deref(), Some(gif));
        assert_eq!(sdk.image_tooltip("https://nottenor.com/cat"), None);
        assert_eq!(sdk.image_tooltip("file:///cat.png"), None);
        sdk.set_setting(0, "showFullUrl", SettingValue::Bool(true))
            .unwrap();
        assert_eq!(sdk.image_tooltip(image).as_deref(), Some(image));
        sdk.set_enabled(0, false).unwrap();
        assert_eq!(sdk.image_tooltip(image), None);
    }
}
