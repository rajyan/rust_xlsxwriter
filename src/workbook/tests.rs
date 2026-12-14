// Workbook unit tests.
//
// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright 2022-2026, John McNamara, jmcnamara@cpan.org

#[cfg(test)]
mod workbook_tests {

    use crate::{test_functions::xml_to_vec, XlsxError};
    use crate::{xmlwriter, CalculationMode, Table, Workbook};
    use pretty_assertions::assert_eq;

    #[test]
    fn test_assemble() {
        let mut workbook = Workbook::default();
        workbook.add_worksheet();

        workbook.assemble_xml_file();

        let got = xmlwriter::cursor_to_str(&workbook.writer);
        let got = xml_to_vec(got);

        let expected = xml_to_vec(
            r#"
            <?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
              <fileVersion appName="xl" lastEdited="4" lowestEdited="4" rupBuild="4505"/>
              <workbookPr defaultThemeVersion="124226"/>
              <bookViews>
                <workbookView xWindow="240" yWindow="15" windowWidth="16095" windowHeight="9660"/>
              </bookViews>
              <sheets>
                <sheet name="Sheet1" sheetId="1" r:id="rId1"/>
              </sheets>
              <calcPr calcId="124519" fullCalcOnLoad="1"/>
            </workbook>
            "#,
        );

        assert_eq!(expected, got);
    }

    #[test]
    fn test_define_name() {
        let mut workbook = Workbook::default();

        // Test invalid defined names.
        let names = vec![
            ".foo",           // Invalid start character.
            "foo bar",        // Space in name
            "Foo,",           // Invalid character ','.
            "Foo/",           // Invalid character '/'.
            "Foo[",           // Invalid character '['.
            "Foo]",           // Invalid character ']'.
            "Foo'",           // Invalid character "'".
            "Foo\"bar",       // Invalid character '"'.
            "Foo:",           // Invalid character ':'.
            "Foo*",           // Invalid character '*'.
            "Sheet1!Foo!Bar", // Invalid character '!'.
            "",               // Blank name.
            "Sheet1!",        // Blank name.
            "!Foo",           // Starts with !.
            "'A!B'Sales",     // Malformed: missing "!" after quoted sheet name.
            "'A!B",           // Malformed: unclosed sheet name quote.
            "'!",             // Malformed: string too short after quote.
            "!",              // Malformed: delimiter only.
        ];

        for name in names {
            let result = workbook.define_name(name, "");
            assert!(
                matches!(result, Err(XlsxError::NameError(_, _))),
                "for name '{name}'"
            );
        }
    }

    #[test]
    fn test_define_name_with_quoted_sheet_name() {
        let mut workbook = Workbook::default();

        // Test local defined names on sheet names that require quoting,
        // including sheet names with the "!" delimiter or escaped quotes.
        let _ = workbook.add_worksheet().set_name("Sheet 1").unwrap();
        let _ = workbook.add_worksheet().set_name("A!B").unwrap();
        let _ = workbook.add_worksheet().set_name("It's").unwrap();

        workbook.define_name("'Sheet 1'!Sales", "=1").unwrap();
        workbook.define_name("'A!B'!Sales", "=2").unwrap();
        workbook.define_name("'It''s'!Sales", "=3").unwrap();

        let result = workbook.save_to_buffer();

        assert!(result.is_ok());
    }

    #[test]
    fn duplicate_worksheets() {
        let mut workbook = Workbook::default();

        let _ = workbook.add_worksheet().set_name("Foo").unwrap();
        let _ = workbook.add_worksheet().set_name("Foo").unwrap();

        let result = workbook.save_to_buffer();
        assert!(matches!(result, Err(XlsxError::SheetnameReused(_))));
    }

    #[test]
    fn duplicate_worksheets_case_insensitive() {
        let mut workbook = Workbook::default();

        let _ = workbook.add_worksheet().set_name("Foo").unwrap();
        let _ = workbook.add_worksheet().set_name("foo").unwrap();

        let result = workbook.save_to_buffer();
        assert!(matches!(result, Err(XlsxError::SheetnameReused(_))));
    }

    #[test]
    fn test_duplicate_table_names() {
        let mut workbook = Workbook::default();
        let worksheet = workbook.add_worksheet();

        let mut table = Table::new().set_name("Foo");

        worksheet.add_table(0, 0, 9, 9, &table).unwrap();

        table = table.set_name("foo");
        worksheet.add_table(10, 10, 19, 19, &table).unwrap();

        let result = workbook.prepare_names();

        assert!(matches!(result, Err(XlsxError::NameReused(_))));
    }

    #[test]
    fn test_duplicate_defined_names() {
        let mut workbook = Workbook::default();

        // Duplicate global defined names. The check is case insensitive.
        workbook.define_name("Foo", "=Sheet1!$A$1").unwrap();
        workbook.define_name("foo", "=Sheet1!$B$1").unwrap();

        let result = workbook.prepare_names();

        assert!(matches!(result, Err(XlsxError::NameReused(_))));
    }

    #[test]
    fn test_duplicate_local_defined_names() {
        let mut workbook = Workbook::default();

        // Duplicate local defined names in the same worksheet scope.
        workbook.define_name("Sheet1!Foo", "=Sheet1!$A$1").unwrap();
        workbook.define_name("Sheet1!foo", "=Sheet1!$B$1").unwrap();

        let result = workbook.prepare_names();

        assert!(matches!(result, Err(XlsxError::NameReused(_))));
    }

    #[test]
    fn test_non_duplicate_defined_names() {
        let mut workbook = Workbook::default();

        // Global and local defined names are in different worksheet scopes and
        // shouldn't conflict.
        workbook.define_name("Foo", "=Sheet1!$A$1").unwrap();
        workbook.define_name("Sheet1!Foo", "=Sheet1!$B$1").unwrap();
        workbook.define_name("Sheet2!Foo", "=Sheet2!$A$1").unwrap();

        let result = workbook.prepare_names();

        assert!(result.is_ok());
    }

    #[test]
    fn test_duplicate_table_and_defined_name() {
        let mut workbook = Workbook::default();

        // Table names share the workbook namespace with global defined names.
        workbook.define_name("Foo", "=Sheet1!$A$1").unwrap();

        let worksheet = workbook.add_worksheet();
        let table = Table::new().set_name("foo");
        worksheet.add_table(0, 0, 9, 9, &table).unwrap();

        let result = workbook.prepare_names();

        assert!(matches!(result, Err(XlsxError::NameReused(_))));
    }

    #[test]
    fn test_table_name_and_local_defined_name() {
        let mut workbook = Workbook::default();

        // Table names conflict with defined names in any scope, including sheet
        // local defined names.
        workbook.define_name("Sheet1!Foo", "=Sheet1!$A$1").unwrap();

        let worksheet = workbook.add_worksheet();
        let table = Table::new().set_name("Foo");
        worksheet.add_table(0, 0, 9, 9, &table).unwrap();

        let result = workbook.prepare_names();

        assert!(matches!(result, Err(XlsxError::NameReused(_))));
    }

    #[test]
    fn non_xml_theme() {
        let mut workbook = Workbook::default();
        let theme_file = "tests/input/themes/empty.xml";

        let result = workbook.use_custom_theme(theme_file);

        assert!(matches!(result, Err(XlsxError::ThemeError(_))));
    }

    #[test]
    fn image_gradient_fills_in_theme() {
        let mut workbook = Workbook::default();
        let theme_file = "tests/input/themes/civic.xml";

        let result = workbook.use_custom_theme(theme_file);

        assert!(matches!(result, Err(XlsxError::ThemeError(_))));
    }

    #[test]
    fn no_theme_file_in_zip() {
        let mut workbook = Workbook::default();
        let theme_file = "tests/input/themes/no_theme.zip";

        let result = workbook.use_custom_theme(theme_file);

        assert!(matches!(result, Err(XlsxError::ThemeError(_))));
    }

    #[test]
    fn duplicate_custom_ui() {
        let mut workbook = Workbook::default();
        let custom_ui = "tests/input/custom_ui/customUI14-01.xml";

        workbook.add_custom_ui(custom_ui).unwrap();
        let result = workbook.add_custom_ui(custom_ui);

        assert!(matches!(result, Err(XlsxError::CustomUiError(_))));
    }

    #[test]
    fn non_custom_ui_xml_file() {
        let mut workbook = Workbook::default();

        let result = workbook.add_custom_ui("tests/input/themes/empty.xml");
        assert!(matches!(result, Err(XlsxError::CustomUiError(_))));

        let result = workbook.add_custom_ui("tests/input/themes/civic.xml");
        assert!(matches!(result, Err(XlsxError::CustomUiError(_))));
    }

    #[test]
    fn custom_ui_part_names() {
        let namespace_2007 = "http://schemas.microsoft.com/office/2006/01/customui";
        let namespace_2010 = "http://schemas.microsoft.com/office/2009/07/customui";

        let test_data = [
            // Check for the Excel 2007 and 2010+ namespaces.
            (format!(r#"<customUI xmlns="{namespace_2007}">"#), Some("customUI")),
            (format!(r#"<customUI xmlns="{namespace_2010}">"#), Some("customUI14")),
            // Check for a declaration, comments and whitespace before the root.
            (
                format!(
                    "\u{feff}<?xml version=\"1.0\"?>\r\n<!-- A comment -->\n <customUI xmlns=\"{namespace_2010}\">"
                ),
                Some("customUI14"),
            ),
            // Check for other attributes and single quotes.
            (
                format!("<customUI onLoad='load' xmlns='{namespace_2007}'>"),
                Some("customUI"),
            ),
            // Check for a namespace prefix.
            (
                format!(r#"<mso:customUI xmlns:mso="{namespace_2010}">"#),
                Some("customUI14"),
            ),
            // Check for a prefix without a matching namespace.
            (format!(r#"<mso:customUI xmlns="{namespace_2010}">"#), None),
            // Check for an unknown namespace.
            (r#"<customUI xmlns="http://example.com/customui">"#.to_string(), None),
            // Check for a missing namespace.
            ("<customUI>".to_string(), None),
            // Check for a different root element.
            (format!(r#"<ribbon xmlns="{namespace_2010}">"#), None),
            // Check for an empty or non-XML file.
            (String::new(), None),
            ("customUI".to_string(), None),
        ];

        for (xml, expected) in test_data {
            assert_eq!(expected, Workbook::custom_ui_part_name(&xml), "{xml}");
        }
    }

    // Test a failure to create a temporary file. The temp dir is removed after
    // it is set to simulate a directory that isn't writable.
    #[test]
    #[cfg(feature = "constant_memory")]
    fn test_tempfile_error() -> Result<(), XlsxError> {
        let tempdir = tempfile::tempdir()?;
        let tempdir_path = tempdir.path().to_path_buf();

        let mut workbook = Workbook::new();
        workbook.set_tempdir(&tempdir_path)?;
        tempdir.close()?;

        let result = workbook.add_worksheet_with_constant_memory();
        assert!(matches!(result, Err(XlsxError::TempFileError(..))));

        let result = workbook.add_worksheet_with_low_memory();
        assert!(matches!(result, Err(XlsxError::TempFileError(..))));

        let result = workbook.new_worksheet_with_constant_memory();
        assert!(matches!(result, Err(XlsxError::TempFileError(..))));

        let result = workbook.new_worksheet_with_low_memory();
        assert!(matches!(result, Err(XlsxError::TempFileError(..))));

        // Failed worksheets shouldn't be added to the workbook.
        assert!(workbook.worksheets.is_empty());
        let worksheet = workbook.add_worksheet();
        assert_eq!("Sheet1", worksheet.name());

        // Standard worksheets don't need a temp file.
        workbook.save_to_buffer()?;

        // A non-existent directory is also an error in set_tempdir().
        let result = workbook.set_tempdir(&tempdir_path);
        assert!(matches!(result, Err(XlsxError::TempFileError(..))));

        // The directory and the underlying IO error are available.
        let Err(error) = result else { unreachable!() };
        let XlsxError::TempFileError(dir, io_error) = &error else {
            unreachable!()
        };
        assert_eq!(&tempdir_path, dir);
        assert_eq!(std::io::ErrorKind::NotFound, io_error.kind());

        // The IO error is also returned as the error source.
        let source = std::error::Error::source(&error)
            .and_then(|source| source.downcast_ref::<std::io::Error>());
        assert_eq!(
            Some(std::io::ErrorKind::NotFound),
            source.map(std::io::Error::kind)
        );

        Ok(())
    }

    // Test the zip compression level for the xlsx container.
    #[test]
    fn test_zip_compression_level() -> Result<(), XlsxError> {
        use crate::Image;

        let create_workbook = |level: Option<u8>| -> Result<Workbook, XlsxError> {
            let mut workbook = Workbook::new();
            if let Some(level) = level {
                workbook.set_zip_compression_level(level);
            }

            let worksheet = workbook.add_worksheet();
            for row in 0..1000 {
                worksheet.write(row, 0, "Hello")?;
                worksheet.write(row, 1, row)?;
            }

            // Binary files are stored uncompressed and shouldn't be affected
            // by the compression level.
            let image = Image::new("tests/input/images/red.png")?;
            worksheet.insert_image(0, 3, &image)?;

            Ok(workbook)
        };

        // Out of range values are ignored.
        let mut workbook = create_workbook(Some(0))?;
        assert_eq!(None, workbook.zip_compression_level);
        let default_size = workbook.save_to_buffer()?.len();

        let workbook = create_workbook(Some(10))?;
        assert_eq!(None, workbook.zip_compression_level);

        // The default level is 6.
        let mut workbook = create_workbook(Some(6))?;
        assert_eq!(default_size, workbook.save_to_buffer()?.len());

        let mut workbook = create_workbook(Some(1))?;
        assert_eq!(Some(1), workbook.zip_compression_level);
        let fast_size = workbook.save_to_buffer()?.len();

        let mut workbook = create_workbook(Some(9))?;
        assert_eq!(Some(9), workbook.zip_compression_level);
        let best_size = workbook.save_to_buffer()?.len();

        assert!(best_size < fast_size);

        Ok(())
    }

    #[test]
    fn test_write_calc_pr() {
        let mut workbook = Workbook::default();

        workbook.write_calc_pr();

        let got = xmlwriter::cursor_to_str(&workbook.writer);
        let expected = r#"<calcPr calcId="124519" fullCalcOnLoad="1"/>"#;

        assert_eq!(expected, got);
    }

    #[test]
    fn test_write_calc_pr_auto() {
        let mut workbook = Workbook::default();
        workbook.set_calculation_mode(CalculationMode::Automatic);

        workbook.write_calc_pr();

        let got = xmlwriter::cursor_to_str(&workbook.writer);
        let expected = r#"<calcPr calcId="124519" fullCalcOnLoad="1"/>"#;

        assert_eq!(expected, got);
    }

    #[test]
    fn test_write_calc_pr_manual() {
        let mut workbook = Workbook::default();
        workbook.set_calculation_mode(CalculationMode::Manual);

        workbook.write_calc_pr();

        let got = xmlwriter::cursor_to_str(&workbook.writer);
        let expected = r#"<calcPr calcId="124519" calcMode="manual" calcOnSave="0"/>"#;

        assert_eq!(expected, got);
    }

    #[test]
    fn test_write_calc_pr_auto_except_tables() {
        let mut workbook = Workbook::default();
        workbook.set_calculation_mode(CalculationMode::Partial);

        workbook.write_calc_pr();

        let got = xmlwriter::cursor_to_str(&workbook.writer);
        let expected = r#"<calcPr calcId="124519" calcMode="autoNoTable" fullCalcOnLoad="1"/>"#;

        assert_eq!(expected, got);
    }

    #[test]
    fn test_write_workbook_view_tab_ratio() {
        let mut workbook = Workbook::default();
        workbook.set_tab_ratio(50);
        workbook.first_sheet = 1;
        workbook.active_tab = 2;

        workbook.write_workbook_view();

        let got = xmlwriter::cursor_to_str(&workbook.writer);
        let expected = r#"<workbookView xWindow="240" yWindow="15" windowWidth="16095" windowHeight="9660" tabRatio="500" firstSheet="1" activeTab="2"/>"#;

        assert_eq!(expected, got);
    }

    #[test]
    fn test_write_workbook_view_tab_ratio_out_of_range() {
        let mut workbook = Workbook::default();
        workbook.set_tab_ratio(101);

        workbook.write_workbook_view();

        let got = xmlwriter::cursor_to_str(&workbook.writer);
        let expected =
            r#"<workbookView xWindow="240" yWindow="15" windowWidth="16095" windowHeight="9660"/>"#;

        assert_eq!(expected, got);
    }

    #[test]
    fn test_write_sheets_with_escapes() {
        let mut workbook = Workbook::new();
        workbook.add_worksheet().set_name("a_x0041_b").unwrap();

        workbook.write_sheets();

        let got = xmlwriter::cursor_to_str(&workbook.writer);
        let got = xml_to_vec(got);

        let expected = xml_to_vec(
            r#"
            <sheets>
              <sheet name="a_x005f_x0041_b" sheetId="1" r:id="rId1"/>
            </sheets>
            "#,
        );

        assert_eq!(expected, got);
    }

    #[test]
    fn test_write_defined_names_with_escapes() {
        let mut workbook = Workbook::new();
        workbook.define_name("a_x0041_b", "=Sheet1!$A$1").unwrap();
        workbook.defined_names = workbook.user_defined_names.clone();

        workbook.write_defined_names();

        let got = xmlwriter::cursor_to_str(&workbook.writer);
        let got = xml_to_vec(got);

        let expected = xml_to_vec(
            r#"
            <definedNames>
              <definedName name="a_x005f_x0041_b">Sheet1!$A$1</definedName>
            </definedNames>
            "#,
        );

        assert_eq!(expected, got);
    }
}

#[cfg(all(test, feature = "streaming"))]
mod streaming_tests {

    use std::collections::BTreeMap;
    use std::io::{Cursor, Read, Write};
    use std::sync::{Arc, Mutex};

    use crate::{
        ConditionalFormatCell, ConditionalFormatCellRule, Format, Image, Workbook, Worksheet,
        XlsxError,
    };
    use pretty_assertions::assert_eq;

    #[derive(Clone, Default)]
    struct SharedBuffer(Arc<Mutex<Vec<u8>>>);

    impl SharedBuffer {
        fn bytes(&self) -> Vec<u8> {
            self.0.lock().map(|data| data.clone()).unwrap_or_default()
        }
    }

    impl Write for SharedBuffer {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0
                .lock()
                .map_err(|_| std::io::Error::other("buffer lock poisoned"))?
                .extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    struct FailingWriter {
        remaining: usize,
    }

    impl Write for FailingWriter {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            if buf.len() > self.remaining {
                return Err(std::io::Error::other("connection closed"));
            }
            self.remaining -= buf.len();
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    // The parts of an xlsx file, without the creation time and the used range
    // that streaming worksheets don't write.
    fn xlsx_parts(data: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, XlsxError> {
        let mut archive = zip::ZipArchive::new(Cursor::new(data))?;
        let mut parts = BTreeMap::new();
        for i in 0..archive.len() {
            let mut file = archive.by_index(i)?;
            let name = file.name()?.to_string();
            if name == "docProps/core.xml" {
                continue;
            }
            let mut content = vec![];
            file.read_to_end(&mut content)?;
            if name.starts_with("xl/worksheets/sheet") {
                let xml = String::from_utf8_lossy(&content).into_owned();
                if let Some(start) = xml.find("<dimension ") {
                    if let Some(len) = xml[start..].find("/>") {
                        content = format!("{}{}", &xml[..start], &xml[start + len + 2..]).into();
                    }
                }
            }
            parts.insert(name, content);
        }
        Ok(parts)
    }

    fn write_region(
        worksheet: &mut Worksheet,
        name: &str,
        color: u32,
        with_image: bool,
    ) -> Result<(), XlsxError> {
        let highlight = Format::new().set_background_color(color);
        let bold = Format::new().set_bold();

        worksheet.set_name(name)?;
        worksheet.set_column_width(0, 14)?;
        worksheet.set_column_format(1, &Format::new().set_num_format("0.00"))?;
        worksheet.set_tab_color(color);
        worksheet.set_freeze_panes(2, 0)?;
        worksheet.merge_range(0, 0, 0, 2, name, &bold)?;
        worksheet.write_row(1, 0, ["Id", "Amount", "Link"])?;
        for row in 2..200 {
            worksheet.write_row(row, 0, [f64::from(row), f64::from(row) * 1.5])?;
            if row % 50 == 0 {
                worksheet.write_url(row, 2, "https://www.rust-lang.org")?;
            }
        }
        let rule = ConditionalFormatCell::new()
            .set_rule(ConditionalFormatCellRule::GreaterThan(150))
            .set_format(&highlight);
        worksheet.add_conditional_format(2, 1, 199, 1, &rule)?;
        worksheet.autofilter(1, 0, 199, 1)?;
        if with_image {
            worksheet.insert_image(2, 4, &Image::new("tests/input/images/red.png")?)?;
        }
        Ok(())
    }

    fn write_summary(workbook: &mut Workbook) -> Result<(), XlsxError> {
        let summary = workbook.add_worksheet();
        summary.set_name("Summary")?;
        summary.write(0, 0, "Rows per region")?;
        summary.write(1, 0, 198)?;
        Ok(())
    }

    #[test]
    fn test_streaming_matches_constant_memory() -> Result<(), XlsxError> {
        let mut workbook = Workbook::new();
        let worksheet = workbook.add_worksheet_with_constant_memory()?;
        write_region(worksheet, "North", 0xFFC7CE, true)?;
        let worksheet = workbook.add_worksheet_with_constant_memory()?;
        write_region(worksheet, "South", 0xC6EFCE, false)?;
        write_summary(&mut workbook)?;
        let expected = xlsx_parts(&workbook.save_to_buffer()?)?;

        let output = SharedBuffer::default();
        let mut workbook = Workbook::new();
        workbook.start_streaming(output.clone())?;
        let worksheet = workbook.add_worksheet_with_streaming()?;
        write_region(worksheet, "North", 0xFFC7CE, true)?;
        let worksheet = workbook.add_worksheet_with_streaming()?;
        write_region(worksheet, "South", 0xC6EFCE, false)?;
        write_summary(&mut workbook)?;
        workbook.finish_streaming()?;
        let got = xlsx_parts(&output.bytes())?;

        assert_eq!(
            expected.keys().collect::<Vec<_>>(),
            got.keys().collect::<Vec<_>>()
        );
        for (name, content) in &expected {
            assert_eq!(
                String::from_utf8_lossy(content),
                String::from_utf8_lossy(&got[name]),
                "{name}"
            );
        }
        Ok(())
    }

    #[test]
    fn test_streaming_formats_of_earlier_standard_worksheet() -> Result<(), XlsxError> {
        let output = SharedBuffer::default();
        let mut workbook = Workbook::new();
        workbook.start_streaming(output.clone())?;

        let first = workbook.add_worksheet();
        let rule = ConditionalFormatCell::new()
            .set_rule(ConditionalFormatCellRule::LessThan(0))
            .set_format(Format::new().set_italic());
        first.add_conditional_format(0, 0, 9, 0, &rule)?;

        let worksheet = workbook.add_worksheet_with_streaming()?;
        write_region(worksheet, "North", 0xFFC7CE, false)?;
        let worksheet = workbook.add_worksheet_with_streaming()?;
        write_region(worksheet, "South", 0xC6EFCE, false)?;

        workbook.finish_streaming()?;
        assert!(xlsx_parts(&output.bytes())?.contains_key("xl/worksheets/sheet3.xml"));
        Ok(())
    }

    #[test]
    fn test_streaming_output_error() -> Result<(), XlsxError> {
        let mut workbook = Workbook::new();
        workbook.start_streaming(FailingWriter { remaining: 10_000 })?;
        let worksheet = workbook.add_worksheet_with_streaming()?;

        let mut error = None;
        for row in 0..100_000 {
            if let Err(e) = worksheet.write_number(row, 0, f64::from(row)) {
                error = Some(e);
                break;
            }
        }
        assert!(matches!(error, Some(XlsxError::IoError(_))));
        assert!(workbook.finish_streaming().is_err());
        Ok(())
    }

    #[test]
    fn test_streaming_misuse() -> Result<(), XlsxError> {
        let mut workbook = Workbook::new();
        assert!(matches!(
            workbook.add_worksheet_with_streaming(),
            Err(XlsxError::ParameterError(_))
        ));

        workbook.start_streaming(SharedBuffer::default())?;
        assert!(matches!(
            workbook.start_streaming(SharedBuffer::default()),
            Err(XlsxError::ParameterError(_))
        ));

        let worksheet = workbook.add_worksheet_with_streaming()?;
        worksheet.write(0, 0, 1)?;
        assert!(matches!(
            workbook.save_to_buffer(),
            Err(XlsxError::ParameterError(_))
        ));
        assert!(matches!(
            workbook.save("streaming_misuse.xlsx"),
            Err(XlsxError::ParameterError(_))
        ));

        workbook.finish_streaming()?;
        assert!(matches!(
            workbook.finish_streaming(),
            Err(XlsxError::ParameterError(_))
        ));
        assert!(matches!(
            workbook.add_worksheet_with_streaming(),
            Err(XlsxError::ParameterError(_))
        ));
        assert!(matches!(
            workbook.save_to_buffer(),
            Err(XlsxError::ParameterError(_))
        ));

        // Rows written after the worksheet was completed are ignored.
        let worksheet = workbook.worksheet_from_index(0)?;
        worksheet.write(5, 0, 1)?;
        worksheet.write(6, 0, 1)?;
        Ok(())
    }

    #[test]
    fn test_streaming_changes_after_write() -> Result<(), XlsxError> {
        // A setting stored before the cell data, changed after the first row.
        let mut workbook = Workbook::new();
        workbook.start_streaming(SharedBuffer::default())?;
        let worksheet = workbook.add_worksheet_with_streaming()?;
        worksheet.write(0, 0, 1)?;
        worksheet.write(1, 0, 1)?;
        worksheet.set_column_width(0, 20)?;
        assert!(matches!(
            workbook.finish_streaming(),
            Err(XlsxError::ParameterError(_))
        ));

        // A completed streaming worksheet that is changed afterwards.
        let mut workbook = Workbook::new();
        workbook.start_streaming(SharedBuffer::default())?;
        let worksheet = workbook.add_worksheet_with_streaming()?;
        worksheet.write(0, 0, 1)?;
        workbook.add_worksheet_with_streaming()?;
        workbook
            .worksheet_from_index(0)?
            .merge_range(3, 0, 3, 2, "", &Format::new())?;
        assert!(matches!(
            workbook.finish_streaming(),
            Err(XlsxError::ParameterError(_))
        ));

        // Another worksheet made active after the first streaming worksheet,
        // which is the active worksheet, was written.
        let mut workbook = Workbook::new();
        workbook.start_streaming(SharedBuffer::default())?;
        let worksheet = workbook.add_worksheet_with_streaming()?;
        worksheet.write(0, 0, 1)?;
        worksheet.write(1, 0, 1)?;
        workbook.add_worksheet().set_active(true);
        assert!(matches!(
            workbook.finish_streaming(),
            Err(XlsxError::ParameterError(_))
        ));
        Ok(())
    }
}
