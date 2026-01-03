use gtk::glib;

/// Scales dimensions to fit within max bounds while maintaining aspect ratio.
pub fn scale_dimensions(width: i32, height: i32, max_width: i32, max_height: i32) -> (i32, i32) {
    if width <= 0 || height <= 0 {
        return (max_width, max_height);
    }

    let width_ratio = max_width as f64 / width as f64;
    let height_ratio = max_height as f64 / height as f64;
    let ratio = width_ratio.min(height_ratio).min(1.0);

    let new_width = (width as f64 * ratio) as i32;
    let new_height = (height as f64 * ratio) as i32;

    (new_width.max(50), new_height.max(50))
}

/// Converts plain text to Pango markup with clickable URLs and @mentions.
pub fn linkify_text(text: &str) -> String {
    let mut result = String::with_capacity(text.len() * 2);
    let mut chars = text.char_indices().peekable();

    while let Some((i, c)) = chars.next() {
        // Check for URLs (http:// or https://)
        if c == 'h' && (text[i..].starts_with("http://") || text[i..].starts_with("https://")) {
            let start = i;
            let mut end = i;
            // Find end of URL (space, newline, or certain punctuation at end)
            while let Some(&(j, ch)) = chars.peek() {
                if ch.is_whitespace() || ch == '<' || ch == '>' {
                    break;
                }
                end = j + ch.len_utf8();
                chars.next();
            }
            let url = &text[start..end];
            // Remove trailing punctuation that's likely not part of URL
            let url = url.trim_end_matches(|c| c == '.' || c == ',' || c == ')' || c == ']');
            let escaped_url = glib::markup_escape_text(url);
            result.push_str(&format!("<a href=\"{}\">{}</a>", escaped_url, escaped_url));
            // Add back any trimmed chars
            let trimmed = end - start - url.len();
            if trimmed > 0 {
                result.push_str(&text[end - trimmed..end]);
            }
        }
        // Check for @mentions
        else if c == '@' {
            let start = i + 1; // Skip the @
            let mut end = start;
            // Username: alphanumeric and underscores, 5-32 chars
            while let Some(&(j, ch)) = chars.peek() {
                if ch.is_alphanumeric() || ch == '_' {
                    end = j + ch.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }
            if end > start && end - start >= 3 {
                let username = &text[start..end];
                result.push_str(&format!("<a href=\"mention:{}\">@{}</a>", username, username));
            } else {
                result.push('@');
                // Put back the chars we consumed
                for ch in text[start..end].chars() {
                    result.push(ch);
                }
            }
        }
        // Regular character - escape for Pango markup
        else {
            match c {
                '<' => result.push_str("&lt;"),
                '>' => result.push_str("&gt;"),
                '&' => result.push_str("&amp;"),
                '\'' => result.push_str("&apos;"),
                '"' => result.push_str("&quot;"),
                _ => result.push(c),
            }
        }
    }

    result
}
