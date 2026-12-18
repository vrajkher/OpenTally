impl Setup {
    fn type_register(&self) -> bool {
        self.mode == "Master records" && self.category == 2 && !self.alter
    }
    fn paint_types(&self, c: &mut Canvas) {
        c.hits.clear();
        c.fill(0, 74, 1252, 690, WHITE);
        c.fill(0, 74, 1252, 19, 0x89bfe4);
        c.b(6, 74, 450, "Chart of Accounts");
        c.b(6, 100, 560, "List of Voucher Types");
        c.right(740, 100, 500, &self.query);
        c.fill(0, 128, 1252, 1, LINE);
        for (i, r) in self.rows.iter().enumerate() {
            let y = 144 + i as i32 * 24;
            if self.pos == i {
                c.fill(0, y, 1252, 23, YELLOW)
            }
            c.b(6, y, 700, &r.0);
            c.hit(0, y, 1252, 23, 1100 + i as u32)
        }
        c.b(6, 735, 500, &format!("{} Voucher Type(s)", self.rows.len()));
        c.fill(1253, 74, 147, 746, PANEL);
        c.button(1256, 434, 141, 218, "Create series");
        c.button(2, 794, 130, 27, "Esc: Back");
        c.button(140, 794, 165, 13, "Enter: Alter");
    }
    fn paint_rule(&self, c: &mut Canvas,from:&str) {
        c.hits.clear();
        c.fill(0, 74, 1252, 690, WHITE);
        c.fill(0, 74, 1252, 19, 0x89bfe4);
        c.b(6, 74, 500, "Voucher Type Alteration");
        c.b(6, 104, 250, "Name");
        c.b(259, 104, 600, self.get(0));
        c.b(16, 155, 350, "General");
        c.t(16, 245, 350, "Numbering behaviour");
        c.b(365, 245, 440, "Retain Original Voucher No.");
        c.fill(40, 305, 1170, 315, 0xf8f8fa);
        c.b(60, 321, 580, "Additional Numbering Details");
        c.fill(42, 434, 1166, 1, LINE);
        for (x, label) in [
            (62, "Restart Numbering"),
            (450, "Prefix Details"),
            (841, "Suffix Details"),
        ] {
            c.b(x, 453, 345, label);
            c.t(x, 491, 344, &format!("Applicable from     {}",date(from)))
        }
        for (i, x, y, w, label) in [
            (1, 365, 184, 365, "Series name"),
            (2, 365, 214, 365, "Method of Voucher Numbering"),
            (3, 365, 360, 180, "Starting Number"),
            (4, 365, 390, 180, "Width of Numerical Part"),
            (5, 450, 535, 345, ""),
            (6, 841, 535, 345, ""),
            (7, 62, 535, 345, ""),
        ] {
            if !label.is_empty() {
                c.t(if i <= 2 { 16 } else { 60 }, y, 304, label)
            }
            if self.pos == i {
                c.fill(x, y, w, 24, 0xffe9af)
            }
            c.b(x + 5, y, w - 10, self.get(i));
            c.hit(x, y, w, 24, 500 + i as u32);
        }
        if matches!(self.pos, 2 | 7) {
            let (x, y) = if self.pos == 2 { (365, 239) } else { (62, 560) };
            for (j, name) in self.options().iter().enumerate() {
                let top = y + j as i32 * 25;
                c.fill(
                    x,
                    top,
                    260,
                    25,
                    if j == self.choice { YELLOW } else { PANEL },
                );
                c.t(x + 6, top, 250, name);
                c.hit(x, top, 260, 25, 600 + j as u32)
            }
        }
        c.t(62,673,1060,"Width 0 leaves numbers unpadded. Restart year begins in April. Tab keeps the current value.");
        c.fill(1253, 74, 147, 746, PANEL);
        c.button(2, 794, 130, 27, "Esc: Back");
        c.button(410, 794, 188, 200, "Ctrl+A: Accept");
    }
}
