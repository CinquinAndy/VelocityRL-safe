/*
 * velocityrl
 * Copyright (c) 2026 bits (https://github.com/bitsfdb/velocityrl)
 * 
 * Licensed under the GNU General Public License v3.0.
 * unauthorized rebranding or stripping of this copyright notice is strictly prohibited.
 */
//! VelocityRL Safe entry point. Upstream's main also configured port 443, a root CA and
//! /etc/hosts (as root on Linux), and ran a watchdog to undo its proxy; none of that exists here.
#![windows_subsystem = "windows"]

fn main() {
  app_lib::run();
}
