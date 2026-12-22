pub fn display_net(name: &str) -> String {
    falcon_engine::font::strings::unescape_string(name)
}

#[cfg(test)]
mod tests {
    use super::display_net;

    #[test]
    fn display_net_shows_the_name_the_user_wrote() {
        let cases = [
            ("/VPP{slash}MCLR", "/VPP/MCLR"),
            ("Net-(J701-DAS{slash}~{DSS}{slash}~{LED1})", "Net-(J701-DAS/~{DSS}/~{LED1})"),
            ("GND", "GND"),
            ("", ""),
            ("{slash}", "/"),
        ];
        for (stored, shown) in cases {
            assert_eq!(display_net(stored), shown, "stored {stored:?}");
        }
    }
}
