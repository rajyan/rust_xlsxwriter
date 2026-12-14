// SPDX-License-Identifier: MIT OR Apache-2.0
//
// Copyright 2022-2026, John McNamara, jmcnamara@cpan.org

//! The following example writes two large worksheets and a summary worksheet
//! in streaming mode.

use rust_xlsxwriter::{Workbook, XlsxError};

fn main() -> Result<(), XlsxError> {
    let mut workbook = Workbook::new();
    workbook.start_streaming(std::fs::File::create("streaming.xlsx")?)?;

    for name in ["North", "South"] {
        let worksheet = workbook.add_worksheet_with_streaming()?;
        worksheet.set_name(name)?;

        // Settings that are written before the cell data, such as column
        // widths and freeze panes, are made before the first row.
        worksheet.set_column_width(0, 12)?;
        worksheet.set_freeze_panes(1, 0)?;

        worksheet.write_row(0, 0, ["Id", "Amount"])?;
        for row in 1..=10_000 {
            worksheet.write_row(row, 0, [f64::from(row), f64::from(row) * 1.5])?;
        }
    }

    // Standard worksheets are written when the workbook is finished.
    let summary = workbook.add_worksheet();
    summary.set_name("Summary")?;
    summary.write(0, 0, "Rows per region")?;
    summary.write(1, 0, 10_000)?;

    workbook.finish_streaming()?;

    Ok(())
}
