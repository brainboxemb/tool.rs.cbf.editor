---
id: ARCH-HEADERS-01
title: Every file says what it is for
status: accepted
proven_by: [tests/all/headers.rs]
---

# Every file says what it is for

Every source file starts with a text that says what it is for, and then the pages in this
folder that explain its choices, in the same way as in CBF. Every test has a text that says
what would go wrong for the user.

`tests/all/headers.rs` refuses a file or a test without this, and a reference to a page that does
not exist.
