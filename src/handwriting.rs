use pdfium_render::prelude::{PdfColor, PdfPoints, PdfPagePathObject, PdfRect,
PdfPageObjectsCommon, PdfPagePaperSize, PdfPageContentRegenerationStrategy};
use image::{GenericImageView, GenericImage};
use std::collections::BTreeMap;
use std::io::Write;

use crate::PdfApp;


#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct SmearStroke {
	pub points: Vec<egui::Pos2>,
	pub brush_size: f32,
	pub color: egui::Color32,
}
impl Default for SmearStroke {
	fn default() -> Self {
		Self {
			points: Vec::new(),
			brush_size: 20.0,
			color: egui::Color32::WHITE,
		}
	}
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToolMode {
	Pen,
	Smear,
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct StrokePoint {
    pub pos: egui::Pos2, // 归一化坐标 (0.0 - 1.0)
    pub width: f32,      // 该点的最终物理宽度
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Stroke {
    pub points: Vec<StrokePoint>, // 这一条线包含的所有点
    pub color: egui::Color32,     // 这一条线专属的颜色
}
pub enum ColorShape {
    Circle,
    Rect,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub enum Annotation {
	Pen(Stroke),
	Smear(SmearStroke),
}

//笔迹
impl PdfApp {
    //// 渲染笔迹：带压力和颜色
    //pub fn draw_pen_on_image(&self, img: &mut image::DynamicImage, stroke: &Stroke, w: u32, h: u32) {
    //    if stroke.points.len() < 2 { return; }
    //    
    //    let rgba = stroke.color.to_array(); // [r, g, b, a]
    //    let color = image::Rgba([rgba[0], rgba[1], rgba[2], rgba[3]]);

    //    // 复刻贝塞尔逻辑
    //    if stroke.points.len() < 3 {
    //        let p1 = stroke.points[0];
    //        let p2 = stroke.points[1];
    //        self.draw_line_on_image(img, p1.pos, p2.pos, p2.width, color, w, h);
    //    } else {
    //        for i in 0..stroke.points.len() - 2 {
    //            let p0 = stroke.points[i];
    //            let p1 = stroke.points[i+1];
    //            let p2 = stroke.points[i+2];

    //            let mid_start = p0.pos.lerp(p1.pos, 0.5);
    //            let mid_end = p1.pos.lerp(p2.pos, 0.5);

    //            let steps = 5;
    //            for s in 0..steps {
    //                let t = s as f32 / steps as f32;
    //                let t_next = (s + 1) as f32 / steps as f32;

    //                let pos_curr = mid_start.lerp(p1.pos, t).lerp(p1.pos.lerp(mid_end, t), t);
    //                let pos_next = mid_start.lerp(p1.pos, t_next).lerp(p1.pos.lerp(mid_end, t_next), t_next);
    //                let current_width = p1.width + (p2.width - p1.width) * t;

    //                self.draw_line_on_image(img, pos_curr, pos_next, current_width, color, w, h);
    //            }
    //        }
    //    }
    //}
	pub fn draw_pen_on_image(&self, img: &mut image::DynamicImage, stroke: &Stroke, w: u32, h: u32) {
		let pts = &stroke.points;
		let n = pts.len();
		if n < 2 { return; }

		let rgba = stroke.color.to_array(); // [r, g, b, a]
		let color = image::Rgba([rgba[0], rgba[1], rgba[2], rgba[3]]);

		// 只有两个点：整段直线
		if n == 2 {
			self.draw_line_on_image(img, pts[0].pos, pts[1].pos, pts[1].width, color, w, h);
			return;
		}

		// ① 起笔：p0 -> mid(p0, p1)
		let head_mid = pts[0].pos.lerp(pts[1].pos, 0.5);
		self.draw_line_on_image(img, pts[0].pos, head_mid, pts[0].width, color, w, h);

		// ② 中间部分：原来的贝塞尔逻辑
		for i in 0..n - 2 {
			let p0 = pts[i];
			let p1 = pts[i + 1];
			let p2 = pts[i + 2];

			let mid_start = p0.pos.lerp(p1.pos, 0.5);
			let mid_end = p1.pos.lerp(p2.pos, 0.5);

			let steps = 5;
			for s in 0..steps {
				let t = s as f32 / steps as f32;
				let t_next = (s + 1) as f32 / steps as f32;

				let pos_curr = mid_start.lerp(p1.pos, t).lerp(p1.pos.lerp(mid_end, t), t);
				let pos_next = mid_start.lerp(p1.pos, t_next).lerp(p1.pos.lerp(mid_end, t_next), t_next);
				let current_width = p1.width + (p2.width - p1.width) * t;

				self.draw_line_on_image(img, pos_curr, pos_next, current_width, color, w, h);
			}
		}

		// ③ 收笔：mid(p[n-2], p[n-1]) -> p[n-1]
		let tail_mid = pts[n - 2].pos.lerp(pts[n - 1].pos, 0.5);
		self.draw_line_on_image(img, tail_mid, pts[n - 1].pos, pts[n - 1].width, color, w, h);
	}

	// 底层绘制方法：将归一化坐标转换为像素坐标并绘制
	pub fn draw_line_on_image(&self, img: &mut image::DynamicImage, p1: egui::Pos2, p2: egui::Pos2, width: f32, color: image::Rgba<u8>, w: u32, h: u32) {
		let x1 = (p1.x * w as f32) as i32;
		let y1 = (p1.y * h as f32) as i32; // 注意：如果是 top-left 坐标系，这里可能不需要 1.0 - p.y，取决于你 to_normalized 的实现
		let x2 = (p2.x * w as f32) as i32;
        let y2 = (p2.y * h as f32) as i32;

        // 这里调用你原来的 draw_line，但增加颜色参数
        draw_line_with_color(img, x1, y1, x2, y2, (width / 2.0) as i32, color);
    }
}
impl PdfApp {
	//pub fn draw_smear_on_image(
	//	&self,
	//	img: &mut image::DynamicImage,
	//	stroke: &SmearStroke,
	//	w: u32,
	//	h: u32,
	//	width_scale: f32,
	//) {
	//	let rgba = stroke.color.to_array();
	//	let color = image::Rgba([rgba[0], rgba[1], rgba[2], rgba[3]]);
	//	let scaled_brush = stroke.brush_size * width_scale;

	//	for window in stroke.points.windows(2) {
	//		self.draw_line_on_image(img, window[0], window[1], scaled_brush, color, w, h);
	//	}
	//}
	pub fn draw_smear_on_image(
		&self,
		img: &mut image::DynamicImage,
		stroke: &SmearStroke,
		w: u32,
		h: u32,
		width_scale: f32,
	) {
		if stroke.points.is_empty() { return; }

		let rgba = stroke.color.to_array();
		let color = image::Rgba([rgba[0], rgba[1], rgba[2], rgba[3]]);
		let scaled_brush = stroke.brush_size * width_scale;

		for window in stroke.points.windows(2) {
			self.draw_line_on_image(img, window[0], window[1], scaled_brush, color, w, h);
		}

		// 起笔 / 收笔方块（与屏幕上一致）
		let half = (scaled_brush / 2.0) as i32;
		for p in [stroke.points[0], stroke.points[stroke.points.len() - 1]] {
			let cx = (p.x * w as f32) as i32;
			let cy = (p.y * h as f32) as i32;
			fill_square_with_color(img, cx, cy, half, color);
		}
	}
	pub fn draw_annotations_on_image(
		&self,
		img: &mut image::DynamicImage,
		page_index: usize,
		ui_width: f32,
	) {
		let Some(annos) = self.annotations.get(&page_index) else {
			return;
		};
		let (w, h) = img.dimensions();
		let width_scale = w as f32 / ui_width.max(1.0);

		for anno in annos {
			match anno {
				Annotation::Pen(stroke) => {
					if stroke.points.len() < 2 {
						continue;
					}
					let rgba = stroke.color.to_array();
					let color = image::Rgba([rgba[0], rgba[1], rgba[2], rgba[3]]);

					if stroke.points.len() < 3 {
						let p1 = stroke.points[0];
						let p2 = stroke.points[1];
						self.draw_line_on_image(
							img,
							p1.pos,
							p2.pos,
							p2.width * width_scale,
							color,
							w,
							h,
						);
					} else {
						for i in 0..stroke.points.len() - 2 {
							let p0 = stroke.points[i];
							let p1 = stroke.points[i + 1];
							let p2 = stroke.points[i + 2];

							let mid_start = p0.pos.lerp(p1.pos, 0.5);
							let mid_end = p1.pos.lerp(p2.pos, 0.5);

							let steps = 5;
							for s in 0..steps {
								let t = s as f32 / steps as f32;
								let t_next = (s + 1) as f32 / steps as f32;

								let pos_curr = mid_start
									.lerp(p1.pos, t)
									.lerp(p1.pos.lerp(mid_end, t), t);
								let pos_next = mid_start
									.lerp(p1.pos, t_next)
									.lerp(p1.pos.lerp(mid_end, t_next), t_next);
								let current_width =
									(p1.width + (p2.width - p1.width) * t) * width_scale;

								self.draw_line_on_image(
									img,
									pos_curr,
									pos_next,
									current_width,
									color,
									w,
									h,
								);
							}
						}
					}
				}
				Annotation::Smear(stroke) => {
					if stroke.points.len() >= 2 {
						self.draw_smear_on_image(img, stroke, w, h, width_scale);
					}
				}
			}
		}
	}
}
fn draw_circle_with_color(img: &mut image::DynamicImage, cx: i32, cy: i32, radius: i32, color: image::Rgba<u8>) {
    let (w, h) = img.dimensions();
    for dx in -radius..=radius {
        for dy in -radius..=radius {
            if dx * dx + dy * dy <= radius * radius {
                let x = cx + dx;
                let y = cy + dy;
                if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                    img.put_pixel(x as u32, y as u32, color);
                }
            }
        }
    }
}
fn draw_line_with_color(
    img: &mut image::DynamicImage,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    thickness: i32,
    color: image::Rgba<u8>,
) {
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };

    let mut err = dx + dy;
    let mut x = x0;
    let mut y = y0;

    loop {
        // 在当前点画一个圆来表示线条的粗细
        // 注意：thickness 实际上是半径
        draw_circle_with_color(img, x, y, thickness, color);

        if x == x1 && y == y1 {
            break;
        }

        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}
fn fill_square_with_color(
	img: &mut image::DynamicImage,
	cx: i32,
	cy: i32,
	half: i32,
	color: image::Rgba<u8>,
) {
	let (w, h) = img.dimensions();
	for y in (cy - half).max(0)..=(cy + half).min(h as i32 - 1) {
		for x in (cx - half).max(0)..=(cx + half).min(w as i32 - 1) {
			img.put_pixel(x as u32, y as u32, color);
		}
	}
}

//保存修改后的pdf
impl PdfApp {
	//pub fn save_as_pdf(&mut self, output_path: std::path::PathBuf) -> Result<(), Box<dyn std::error::Error>> {
	//	let doc = self.pdf_doc.as_ref().ok_or("No document loaded")?;

	//	for (&page_index, annos) in &self.annotations {
	//		let mut page = doc.pages().get(page_index as u16)?;

	//		// 预先获取页面度量信息
	//		let Some(metrics) = self.get_page_metrics_tuple(&page) else { continue; };

	//		// 核心：按用户操作的先后顺序写入 PDF
	//		for anno in annos {
	//			match anno {
	//				Annotation::Pen(stroke) => {
	//					self.apply_single_pen_stroke(doc, &mut page, stroke, metrics)?;
	//				}
	//				//Annotation::Eraser(stroke) => {
	//				Annotation::Smear(stroke) => {
	//					//self.apply_single_eraser(doc, &mut page, stroke, metrics)?;
	//					self.apply_single_smear(doc, &mut page, stroke, metrics)?;
	//				}
	//			}
	//		}
	//	}

	//	doc.save_to_file(&output_path)?;
	//	Ok(())
	//}
pub fn save_as_pdf(&mut self, output_path: std::path::PathBuf) -> Result<(), Box<dyn std::error::Error>> {
	let src = self.pdf_doc.as_ref().ok_or("No document loaded")?;

	// 在副本上写入笔迹：不改动内存里正在显示的文档，多次保存也不会重复叠加
	let bytes = src.save_to_bytes()?;
	let doc = self.pdfium.load_pdf_from_byte_vec(bytes, None)?;

	for (&page_index, annos) in &self.annotations {
		let mut page = doc.pages().get(page_index as u16)?;

		// 预先获取页面度量信息
		let Some(metrics) = self.get_page_metrics_tuple(&page) else { continue; };

		// 批量添加对象期间暂停自动重新生成页面内容，写完后统一生成一次
		page.set_content_regeneration_strategy(PdfPageContentRegenerationStrategy::Manual);

		// 按用户操作的先后顺序写入 PDF
		for anno in annos {
			match anno {
				Annotation::Pen(stroke) => {
					self.apply_single_pen_stroke(&doc, &mut page, stroke, metrics)?;
				}
				Annotation::Smear(stroke) => {
					self.apply_single_smear(&doc, &mut page, stroke, metrics)?;
				}
			}
		}

		page.regenerate_content()?;
	}

	doc.save_to_file(&output_path)?;
	Ok(())
}
	// 辅助函数，将 metrics 转为元组方便传递
	pub fn get_page_metrics_tuple(&self, page: &pdfium_render::prelude::PdfPage) -> Option<(f32, f32, f32, f32, f32)> {
		let bounds = page.boundaries().crop().ok().or_else(|| page.boundaries().media().ok())?.bounds;
		let left = bounds.left().value;
		let bottom = bounds.bottom().value;
		let pw = (bounds.right().value - left).abs();
		let ph = (bounds.top().value - bottom).abs();
		let scale_factor = pw / self.last_pdf_width.max(1.0);
		Some((left, bottom, pw, ph, scale_factor))
	}
}
impl PdfApp {
	// 处理单条擦除
	//pub fn apply_single_smear<'a>(
	//	&self,
	//	doc: &pdfium_render::prelude::PdfDocument<'a>,
	//	page: &mut pdfium_render::prelude::PdfPage<'a>,
	//	//stroke: &EraseStroke,
	//	stroke: &SmearStroke,
	//	metrics: (f32, f32, f32, f32, f32),
	//) -> Result<(), Box<dyn std::error::Error>> {
	//	let (left, bottom, pw, ph, scale_factor) = metrics;

	//	let stroke_width = PdfPoints::new(stroke.brush_size * scale_factor);
	//	let stroke_color = PdfColor::new(stroke.color.r(), stroke.color.g(), stroke.color.b(), stroke.color.a());

	//	let map = |p: &egui::Pos2| {
	//		let x = left + p.x * pw;
	//		let y = bottom + (1.0 - p.y) * ph;
	//		(PdfPoints::new(x), PdfPoints::new(y))
	//	};

	//	let (sx, sy) = map(&stroke.points[0]);
	//	let mut path = PdfPagePathObject::new(doc, sx, sy, Some(stroke_color), Some(stroke_width), None)?;

	//	for p in stroke.points.iter().skip(1) {
	//		let (nx, ny) = map(p);
	//		let _ = path.line_to(nx, ny);
	//	}
	//	page.objects_mut().add_path_object(path)?;
	//	Ok(())
	//}
pub fn apply_single_smear<'a>(
	&self,
	doc: &pdfium_render::prelude::PdfDocument<'a>,
	page: &mut pdfium_render::prelude::PdfPage<'a>,
	stroke: &SmearStroke,
	metrics: (f32, f32, f32, f32, f32),
) -> Result<(), Box<dyn std::error::Error>> {
	if stroke.points.is_empty() {
		return Ok(()); // 同时避免越界
	}

	let (left, bottom, pw, ph, scale_factor) = metrics;
	let brush = stroke.brush_size * scale_factor;
	let stroke_color = PdfColor::new(stroke.color.r(), stroke.color.g(), stroke.color.b(), stroke.color.a());

	let to_pt = |p: &egui::Pos2| (left + p.x * pw, bottom + (1.0 - p.y) * ph);

	// 中间的折线
	if stroke.points.len() >= 2 {
		let (sx, sy) = to_pt(&stroke.points[0]);
		let mut path = PdfPagePathObject::new(
			doc,
			PdfPoints::new(sx),
			PdfPoints::new(sy),
			Some(stroke_color),
			Some(PdfPoints::new(brush)),
			None,
		)?;
		for p in stroke.points.iter().skip(1) {
			let (nx, ny) = to_pt(p);
			let _ = path.line_to(PdfPoints::new(nx), PdfPoints::new(ny));
		}
		page.objects_mut().add_path_object(path)?;
	}

	// 起笔 / 收笔方块（填充，无描边）
	let half = brush / 2.0;
	for p in [&stroke.points[0], &stroke.points[stroke.points.len() - 1]] {
		let (cx, cy) = to_pt(p);
		let rect = PdfRect::new(
			PdfPoints::new(cy - half), // bottom
			PdfPoints::new(cx - half), // left
			PdfPoints::new(cy + half), // top
			PdfPoints::new(cx + half), // right
		);
		let square = PdfPagePathObject::new_rect(doc, rect, None, None, Some(stroke_color))?;
		page.objects_mut().add_path_object(square)?;
	}

	Ok(())
}
	// 处理单条笔迹 (含压力感应插值)
	//pub fn apply_single_pen_stroke<'a>(
	//	&self,
	//	doc: &pdfium_render::prelude::PdfDocument<'a>,
	//	page: &mut pdfium_render::prelude::PdfPage<'a>,
	//	stroke: &Stroke,
	//	metrics: (f32, f32, f32, f32, f32),
	//) -> Result<(), Box<dyn std::error::Error>> {
	//	let (left, bottom, pw, ph, scale_factor) = metrics;

	//	let map_pos = |p: egui::Pos2| {
	//		let x = left + p.x * pw;
	//		let y = bottom + (1.0 - p.y) * ph;
	//		(PdfPoints::new(x), PdfPoints::new(y))
	//	};

	//	let stroke_color = Some(PdfColor::new(stroke.color.r(), stroke.color.g(), stroke.color.b(), stroke.color.a()));

	//	if stroke.points.len() < 3 {
	//		let (sx, sy) = map_pos(stroke.points[0].pos);
	//		let (ex, ey) = map_pos(stroke.points[1].pos);
	//		let width = Some(PdfPoints::new(stroke.points[1].width * scale_factor));
	//		let mut path = PdfPagePathObject::new(doc, sx, sy, stroke_color, width, None)?;
	//		path.line_to(ex, ey).ok();
	//		page.objects_mut().add_path_object(path)?;
	//	} else {
	//		for i in 0..stroke.points.len() - 2 {
	//			let p0 = &stroke.points[i];
	//			let p1 = &stroke.points[i+1];
	//			let p2 = &stroke.points[i+2];

	//			let mid_start = p0.pos.lerp(p1.pos, 0.5);
	//			let mid_end = p1.pos.lerp(p2.pos, 0.5);

	//			let steps = 5;
	//			for s in 0..steps {
	//				let t = s as f32 / steps as f32;
	//				let t_next = (s + 1) as f32 / steps as f32;

	//				let pos_curr = mid_start.lerp(p1.pos, t).lerp(p1.pos.lerp(mid_end, t), t);
	//				let pos_next = mid_start.lerp(p1.pos, t_next).lerp(p1.pos.lerp(mid_end, t_next), t_next);
	//				let current_width = (p1.width + (p2.width - p1.width) * t) * scale_factor;

	//				let (sx, sy) = map_pos(pos_curr);
	//				let (nx, ny) = map_pos(pos_next);

	//				let mut path_seg = PdfPagePathObject::new(doc, sx, sy, stroke_color, Some(PdfPoints::new(current_width)), None)?;
	//				path_seg.line_to(nx, ny).ok();
	//				page.objects_mut().add_path_object(path_seg)?;
	//			}
	//		}
	//	}
	//	Ok(())
	//}
pub fn apply_single_pen_stroke<'a>(
	&self,
	doc: &pdfium_render::prelude::PdfDocument<'a>,
	page: &mut pdfium_render::prelude::PdfPage<'a>,
	stroke: &Stroke,
	metrics: (f32, f32, f32, f32, f32),
) -> Result<(), Box<dyn std::error::Error>> {
	let pts = &stroke.points;
	let n = pts.len();
	if n < 2 {
		return Ok(()); // 不足两个点，没有可画的内容（同时避免越界）
	}

	let (left, bottom, pw, ph, scale_factor) = metrics;

	let map_pos = |p: egui::Pos2| {
		let x = left + p.x * pw;
		let y = bottom + (1.0 - p.y) * ph;
		(PdfPoints::new(x), PdfPoints::new(y))
	};

	let stroke_color = Some(PdfColor::new(
		stroke.color.r(),
		stroke.color.g(),
		stroke.color.b(),
		stroke.color.a(),
	));

	// 画一小段：从 a 到 b，宽度 width（屏幕像素，内部乘以 scale_factor）
	let mut add_seg = |a: egui::Pos2, b: egui::Pos2, width: f32| -> Result<(), Box<dyn std::error::Error>> {
		let (sx, sy) = map_pos(a);
		let (ex, ey) = map_pos(b);
		let mut path = PdfPagePathObject::new(
			doc, sx, sy, stroke_color,
			Some(PdfPoints::new(width * scale_factor)),
			None,
		)?;
		path.line_to(ex, ey).ok();
		page.objects_mut().add_path_object(path)?;
		Ok(())
	};

	// 只有两个点：整段直线
	if n == 2 {
		add_seg(pts[0].pos, pts[1].pos, pts[1].width)?;
		return Ok(());
	}

	// ① 起笔：p0 -> mid(p0, p1)
	let head_mid = pts[0].pos.lerp(pts[1].pos, 0.5);
	add_seg(pts[0].pos, head_mid, pts[0].width)?;

	// ② 中间部分：原来的贝塞尔逻辑
	for i in 0..n - 2 {
		let p0 = &pts[i];
		let p1 = &pts[i + 1];
		let p2 = &pts[i + 2];

		let mid_start = p0.pos.lerp(p1.pos, 0.5);
		let mid_end = p1.pos.lerp(p2.pos, 0.5);

		let steps = 5;
		for s in 0..steps {
			let t = s as f32 / steps as f32;
			let t_next = (s + 1) as f32 / steps as f32;

			let pos_curr = mid_start.lerp(p1.pos, t).lerp(p1.pos.lerp(mid_end, t), t);
			let pos_next = mid_start.lerp(p1.pos, t_next).lerp(p1.pos.lerp(mid_end, t_next), t_next);
			let current_width = p1.width + (p2.width - p1.width) * t;

			add_seg(pos_curr, pos_next, current_width)?;
		}
	}

	// ③ 收笔：mid(p[n-2], p[n-1]) -> p[n-1]
	let tail_mid = pts[n - 2].pos.lerp(pts[n - 1].pos, 0.5);
	add_seg(tail_mid, pts[n - 1].pos, pts[n - 1].width)?;

	Ok(())
}
}

// 真压感 -> 宽度系数：0.4 ~ 1.6，压力 0.5 时正好是 pen_size
fn force_to_factor(force: f32) -> f32 {
    0.4 + 1.2 * force.clamp(0.0, 1.0)
}
// 伪压感 -> 宽度系数：慢速 1.0，快速最细到 0.6
fn speed_to_factor(speed: f32) -> f32 {
    let v = (speed / 1500.0).clamp(0.0, 1.0); // 1500 px/s 以上视为"很快"
    1.0 - 0.4 * v
}
impl PdfApp {
	pub	fn handle_edit_mode(&mut self, ui: &mut egui::Ui, aligned_rect: egui::Rect) {
		// 上一帧松手留下的临时笔迹,这一帧静态层已经包含它了,可以清掉
		if self.pending_clear_pen {
			self.current_pen_stroke.clear();
			self.pending_clear_pen = false;
		}
		if self.pending_clear_smear {
			self.current_smear_stroke.clear();
			self.pending_clear_smear = false;
		}

		let resp = ui.interact(
			aligned_rect,
			ui.id().with("edit_layer"),
			egui::Sense::drag(),
		);

		// 当前鼠标位置（统一转换）
		let pointer_pos = resp.interact_pointer_pos();

		// =========================================================
		// 1. 处理输入（只负责“收集数据”，不负责绘制）
		// =========================================================
		if let Some(pos) = pointer_pos {
			let p = self.to_normalized(pos, aligned_rect);

			match self.tool_mode {
				ToolMode::Pen => {
					let now = ui.input(|i| i.time) as f32;
					let p = self.to_normalized(pos, aligned_rect);
					let hardware_force = ui.input(|i| {
						i.events.iter().find_map(|e| {
							if let egui::Event::Touch { force, .. } = e {
								*force 
							} else {
								None
							}
						})
					});

					if resp.drag_started() {
						let now = ui.input(|i| i.time) as f32;
						self.last_time_stamp = now; // 初始化时间
						//let start_factor = hardware_force.map(force_to_factor).unwrap_or(1.0);
						//self.last_pressure = start_factor;
						//self.current_pen_stroke = vec![StrokePoint {
						//	pos: p,
						//	width: self.pen_size * start_factor,
						//}];
						let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
						let p0 = self.to_normalized(origin, aligned_rect);

						let start_factor = hardware_force.map(force_to_factor).unwrap_or(1.0);
						self.last_pressure = start_factor;
						let w = self.pen_size * start_factor;

						self.current_pen_stroke = vec![StrokePoint { pos: p0, width: w }];
						if p0 != p {
							self.current_pen_stroke.push(StrokePoint { pos: p, width: w });
						}
					} else if resp.dragged() {
						if let Some(last_point) = self.current_pen_stroke.last() {
							let dist = last_point.pos.distance(p) * aligned_rect.width();
							const MIN_DIST_PX: f32 = 2.0;
							if dist >= MIN_DIST_PX {
								let dt = (now - self.last_time_stamp).max(0.001);
								let speed = dist / dt;
								self.last_time_stamp = now;

								//let target_pressure = if let Some(force) = hardware_force {
								//	force
								//} else {
								//	0.8 + (speed / 2000.0).min(0.4)
								//};

								//let alpha = 0.4;
								//let smooth_pressure = self.last_pressure * (1.0 - alpha) + target_pressure * alpha;
								//self.last_pressure = smooth_pressure;

								//self.current_pen_stroke.push(StrokePoint {
								//	pos: p,
								//	width: self.pen_size * smooth_pressure,
								//});
								let target_factor = match hardware_force {
									Some(f) => force_to_factor(f),
									None => speed_to_factor(speed),
								};

								let alpha = 0.3;
								let smooth_factor = self.last_pressure * (1.0 - alpha) + target_factor * alpha;
								self.last_pressure = smooth_factor;

								self.current_pen_stroke.push(StrokePoint {
									pos: p,
									width: self.pen_size * smooth_factor,
								});
							}
						}
					}
				}

				//ToolMode::Smear => {
				//	if resp.drag_started() {
				//		//self.current_eraser_stroke.clear();
				//		self.current_smear_stroke.clear();
				//		//self.current_eraser_stroke.push(p);
				//		self.current_smear_stroke.push(p);
				//	} else if resp.dragged() {
				//		//if self.current_eraser_stroke.last() != Some(&p) {
				//		if self.current_smear_stroke.last() != Some(&p) {
				//			//self.current_eraser_stroke.push(p);
				//			self.current_smear_stroke.push(p);
				//		}
				//	}
				//}
				ToolMode::Smear => {
					if resp.drag_started() {
						// 起点用按下瞬间的位置，而不是拖动判定触发时的位置
						let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
						let p0 = self.to_normalized(origin, aligned_rect);

						self.current_smear_stroke.clear();
						self.current_smear_stroke.push(p0);
						if p0 != p {
							self.current_smear_stroke.push(p);
						}
					} else if resp.dragged() {
						if self.current_smear_stroke.last() != Some(&p) {
							self.current_smear_stroke.push(p);
						}
					}
				}
			}
		}

		// =========================================================
		// 2. 收尾（保存数据）
		// =========================================================
		if resp.drag_stopped() {
			match self.tool_mode {
				ToolMode::Pen => {
					if let Some(end) = ui.input(|i| i.pointer.latest_pos()) {
						let pe = self.to_normalized(end, aligned_rect);
						if let Some(last) = self.current_pen_stroke.last().copied() {
							if last.pos.distance(pe) * aligned_rect.width() > 0.5 {
								self.current_pen_stroke.push(StrokePoint { pos: pe, width: last.width });
							}
						}
					}
					if !self.current_pen_stroke.is_empty() {
						let stroke = Stroke {
							points: self.current_pen_stroke.clone(),
							color: self.pen_color,
						};
						self.annotations
							.entry(self.current_page)
							.or_default()
							.push(Annotation::Pen(stroke)); // 统一推入
					}
					//self.current_pen_stroke.clear();
					self.pending_clear_pen = true;
				}
				ToolMode::Smear => {
					// 收笔：补上松手时的位置
					if let Some(end) = ui.input(|i| i.pointer.latest_pos()) {
						let pe = self.to_normalized(end, aligned_rect);
						if let Some(last) = self.current_smear_stroke.last().copied() {
							if last.distance(pe) * aligned_rect.width() > 0.5 {
								self.current_smear_stroke.push(pe);
							}
						}
					}
					if !self.current_smear_stroke.is_empty() {
						let stroke = SmearStroke {
							points: self.current_smear_stroke.clone(),
							brush_size: self.smear_size,
							color: self.smear_color,
						};
						self.annotations
							.entry(self.current_page)
							.or_default()
							.push(Annotation::Smear(stroke)); // 统一推入
					}
					//self.current_smear_stroke.clear();
					self.pending_clear_smear = true;
				}
			}
				self.mark_notes_dirty();
				ui.ctx().request_repaint(); // 保证下一帧一定会来清理
		}

		// =========================================================
		// 3. 渲染（只负责画，不负责改数据）
		// =========================================================
		let painter = ui.painter().with_clip_rect(aligned_rect);

		// -------- 当前正在画的 --------
		if self.current_pen_stroke.len() >= 2 {
			//self.draw_pressure_segments(&painter, &self.current_pen_stroke, aligned_rect, self.pen_color);
			self.draw_pressure_segments(&painter, &self.current_pen_stroke, aligned_rect, self.pen_color);
		}
		if self.current_smear_stroke.len() >= 2 {
			//let pts: Vec<egui::Pos2> = self.current_smear_stroke.iter()
			//	.map(|p| self.from_normalized(*p, aligned_rect))
			//	.collect();
			//	painter.add(egui::Shape::line(pts, egui::Stroke::new(self.smear_size, self.smear_color)));
			self.paint_smear_stroke(
				&painter,
				&self.current_smear_stroke,
				aligned_rect,
				self.smear_size,
				self.smear_color,
			);
		}

		// =========================================================
		// 4. 光标
		// =========================================================
		self.draw_tool_cursor(ui, aligned_rect);
	}
}
impl PdfApp {
	//fn draw_pressure_segments(
	//	&self,
	//	painter: &egui::Painter,
	//	stroke: &[StrokePoint],
	//	rect: egui::Rect,
	//	color: egui::Color32,
	//) {
	//	if stroke.len() < 2 { return; }

	//	// 转换为屏幕坐标和宽度
	//	let pts: Vec<(egui::Pos2, f32)> = stroke.iter()
	//		.map(|p| (self.from_normalized(p.pos, rect), p.width))
	//		.collect();

	//	if pts.len() < 3 {
	//		painter.line_segment(
	//			[pts[0].0, pts[1].0], 
	//			egui::Stroke::new(pts[1].1, color)
	//		);
	//		return;
	//	}

	//	for i in 0..pts.len() - 2 {
	//		let p0 = pts[i];
	//		let p1 = pts[i+1];
	//		let p2 = pts[i+2];

	//		let mid_start = p0.0.lerp(p1.0, 0.5);
	//		let mid_end = p1.0.lerp(p2.0, 0.5);

	//		let steps = 5;
	//		for s in 0..steps {
	//			let t = s as f32 / steps as f32;
	//			let t_next = (s + 1) as f32 / steps as f32;

	//			// 二次贝塞尔插值
	//			let pos_curr = mid_start.lerp(p1.0, t).lerp(p1.0.lerp(mid_end, t), t);
	//			let pos_next = mid_start.lerp(p1.0, t_next).lerp(p1.0.lerp(mid_end, t_next), t_next);

	//			// 手动实现 f32 的 lerp: start + (end - start) * t
	//			let current_width = p1.1 + (p2.1 - p1.1) * t;

	//			painter.line_segment(
	//				[pos_curr, pos_next],
	//				egui::Stroke::new(current_width, color)
	//			);
	//			painter.circle_filled(pos_next, current_width * 0.5, color);
	//		}
	//	}
	//}
	fn draw_pressure_segments(
		&self,
		painter: &egui::Painter,
		stroke: &[StrokePoint],
		rect: egui::Rect,
		color: egui::Color32,
	) {
		if stroke.len() < 2 { return; }

		let pts: Vec<(egui::Pos2, f32)> = stroke.iter()
			.map(|p| (self.from_normalized(p.pos, rect), p.width))
			.collect();
		let n = pts.len();

		// 只有两个点：整段直线，两端圆头
		if n == 2 {
			painter.line_segment([pts[0].0, pts[1].0], egui::Stroke::new(pts[1].1, color));
			painter.circle_filled(pts[0].0, pts[1].1 * 0.5, color);
			painter.circle_filled(pts[1].0, pts[1].1 * 0.5, color);
			return;
		}

		// ① 起笔：p0 -> mid(p0, p1)（贝塞尔循环不会画这一段）
		let head_mid = pts[0].0.lerp(pts[1].0, 0.5);
		painter.line_segment([pts[0].0, head_mid], egui::Stroke::new(pts[0].1, color));
		painter.circle_filled(pts[0].0, pts[0].1 * 0.5, color); // 起笔圆头
		painter.circle_filled(head_mid, pts[0].1 * 0.5, color);

		// ② 中间部分：原来的贝塞尔循环，不变
		for i in 0..n - 2 {
			let p0 = pts[i];
			let p1 = pts[i + 1];
			let p2 = pts[i + 2];

			let mid_start = p0.0.lerp(p1.0, 0.5);
			let mid_end = p1.0.lerp(p2.0, 0.5);

			let steps = 5;
			for s in 0..steps {
				let t = s as f32 / steps as f32;
				let t_next = (s + 1) as f32 / steps as f32;

				let pos_curr = mid_start.lerp(p1.0, t).lerp(p1.0.lerp(mid_end, t), t);
				let pos_next = mid_start.lerp(p1.0, t_next).lerp(p1.0.lerp(mid_end, t_next), t_next);
				let current_width = p1.1 + (p2.1 - p1.1) * t;

				painter.line_segment(
					[pos_curr, pos_next],
					egui::Stroke::new(current_width, color),
				);
				painter.circle_filled(pos_next, current_width * 0.5, color);
			}
		}

		// ③ 收笔：mid(p[n-2], p[n-1]) -> p[n-1]
		let tail_mid = pts[n - 2].0.lerp(pts[n - 1].0, 0.5);
		painter.line_segment([tail_mid, pts[n - 1].0], egui::Stroke::new(pts[n - 1].1, color));
		painter.circle_filled(pts[n - 1].0, pts[n - 1].1 * 0.5, color); // 收笔圆头
	}
}
impl PdfApp {
	pub fn paint_static_annotations(&self, ui: &mut egui::Ui, aligned_rect: egui::Rect) {
		let painter = ui.painter().with_clip_rect(aligned_rect);

		if let Some(annos) = self.annotations.get(&self.current_page) {
			for anno in annos {
				match anno {
					Annotation::Pen(stroke) => {
						if stroke.points.len() >= 2 {
							self.draw_pressure_segments(&painter, &stroke.points, aligned_rect, stroke.color);
						}
					}
					//Annotation::Eraser(stroke) => {
					Annotation::Smear(stroke) => {
						if stroke.points.len() >= 2 {
							//let pts: Vec<egui::Pos2> = stroke.points.iter()
							//	.map(|p| self.from_normalized(*p, aligned_rect))
							//	.collect();
							//painter.add(egui::Shape::line(
							//		pts,
							//		egui::Stroke::new(stroke.brush_size, stroke.color),
							//));
							self.paint_smear_stroke(
								&painter,
								&stroke.points,
								aligned_rect,
								stroke.brush_size,
								stroke.color,
							);
						}
					}
				}
			}
		}
	}
}
impl PdfApp {
fn to_normalized(&self, pos: egui::Pos2, rect: egui::Rect) -> egui::Pos2 {
    egui::pos2(
        (pos.x - rect.min.x) / rect.width(),
        (pos.y - rect.min.y) / rect.height(),
    )
}
fn from_normalized(&self, p: egui::Pos2, rect: egui::Rect) -> egui::Pos2 {
    egui::pos2(
        rect.min.x + p.x * rect.width(),
        rect.min.y + p.y * rect.height(),
    )
}
fn current_brush_color(&self) -> egui::Color32 {
    match self.tool_mode {
        ToolMode::Pen => self.pen_color,
        //ToolMode::Eraser => egui::Color32::WHITE,
        ToolMode::Smear => egui::Color32::WHITE,
    }
}

fn current_brush_size(&self) -> f32 {
    match self.tool_mode {
        ToolMode::Pen => self.pen_size,
        //ToolMode::Eraser => self.eraser_size,
        ToolMode::Smear => self.smear_size,
    }
}
fn draw_tool_cursor(&self, ui: &egui::Ui, rect: egui::Rect) {
    let Some(mouse_pos) = ui.ctx().pointer_hover_pos() else {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Default);
        return;
    };

    let ui_blocking = ui.ctx().wants_pointer_input();

    if ui_blocking || !rect.contains(mouse_pos) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Default);
        return;
    }

    ui.ctx().set_cursor_icon(egui::CursorIcon::None);

    match self.tool_mode {
        //ToolMode::Eraser => self.draw_eraser_cursor(ui, mouse_pos),
        ToolMode::Smear => self.draw_smear_cursor(ui, mouse_pos),
        ToolMode::Pen => self.draw_pen_cursor(ui, mouse_pos),
    }
}
//fn draw_eraser_cursor(&self, ui: &egui::Ui, mouse_pos: egui::Pos2) {
fn draw_smear_cursor(&self, ui: &egui::Ui, mouse_pos: egui::Pos2) {
    ui.ctx().set_cursor_icon(egui::CursorIcon::None);

    let size = self.current_brush_size();
    let rect = egui::Rect::from_center_size(mouse_pos, egui::vec2(size, size));

    ui.painter().rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.5_f32, egui::Color32::from_black_alpha(200)),
        egui::StrokeKind::Middle,
    );
}
fn draw_pen_cursor(&self, ui: &egui::Ui, mouse_pos: egui::Pos2) {
    ui.ctx().set_cursor_icon(egui::CursorIcon::None);

    let painter = ui.painter();
    let size = self.current_brush_size();

    painter.circle_stroke(
        mouse_pos,
        size * 0.5,
        egui::Stroke::new(1.0_f32, egui::Color32::from_white_alpha(200)),
    );

    painter.circle_filled(
        mouse_pos,
        2.0,
        self.current_brush_color(),
    );
}
}
// 画一条涂抹笔迹：折线 + 起笔/收笔方块（边长 = 笔刷大小，与光标一致）
impl PdfApp {
fn paint_smear_stroke(
	&self,
	painter: &egui::Painter,
	points: &[egui::Pos2], // 归一化坐标
	rect: egui::Rect,
	size: f32,
	color: egui::Color32,
) {
	if points.is_empty() { return; }

	let pts: Vec<egui::Pos2> = points.iter().map(|p| self.from_normalized(*p, rect)).collect();
	let first = pts[0];
	let last = pts[pts.len() - 1];

	if pts.len() >= 2 {
		painter.add(egui::Shape::line(pts, egui::Stroke::new(size, color)));
	}
	for c in [first, last] {
		painter.rect_filled(
			egui::Rect::from_center_size(c, egui::vec2(size, size)),
			0.0,
			color,
		);
	}
}
}

// 在当前页之前或之后插入一张与当前页同尺寸的空白页，并跳转到新页
pub enum PageOp {
    Inserted { idx: usize },
    Deleted {
        idx: usize,
        page_doc: pdfium_render::prelude::PdfDocument<'static>, // 只含被删的那一页
        annos: Option<Vec<Annotation>>,
        rotation: f32,
    },
}
impl PdfApp {
    const MAX_PAGE_UNDO: usize = 100; // 限制条数避免占内存

    /// 页面变动后的统一收尾：跳页、清缓存、重建目录
    fn after_page_change(&mut self, new_current: usize) {
        let total = self.pdf_doc.as_ref().map_or(0, |d| d.pages().len() as usize);
        self.current_page = new_current.min(total.saturating_sub(1));
        self.texture = None;
        self.link_cache.clear();
        self.last_link_rect = None;
        self.last_link_page = None;
        self.current_pen_stroke.clear();
        self.current_smear_stroke.clear();
        self.pending_clear_pen = false;
        self.pending_clear_smear = false;
        self.build_toc();
				self.mark_notes_dirty();
    }

    /// 页码 >= idx 的批注整体后移一位（插页用）
    fn shift_annotations_up(&mut self, idx: usize) {
        let old = std::mem::take(&mut self.annotations);
        self.annotations = old
            .into_iter()
            .map(|(k, v)| (if k >= idx { k + 1 } else { k }, v))
            .collect();
    }

    /// 页码 > idx 的批注整体前移一位（删页用，调用前应已移除 idx 页自己的批注）
    fn shift_annotations_down(&mut self, idx: usize) {
        let old = std::mem::take(&mut self.annotations);
        self.annotations = old
            .into_iter()
            .map(|(k, v)| (if k > idx { k - 1 } else { k }, v))
            .collect();
    }

    fn push_page_undo(&mut self, op: PageOp) {
        self.page_undo.push(op);
        if self.page_undo.len() > Self::MAX_PAGE_UNDO {
            self.page_undo.remove(0);
        }
    }

    /// 在当前页之前/之后插入与当前页同尺寸的空白页，并跳转过去
    pub fn insert_blank_page(&mut self, after: bool) {
        let cur = self.current_page;
        let idx = if after { cur + 1 } else { cur };

        let ok = {
            let Some(doc) = self.pdf_doc.as_mut() else { return; };
            let size = {
                let Ok(page) = doc.pages().get(cur as u16) else { return; };
                PdfPagePaperSize::Custom(page.width(), page.height())
            };
            doc.pages_mut().create_page_at_index(size, idx as u16).is_ok()
        };
        if !ok {
            return;
        }

        self.shift_annotations_up(idx);
        if idx <= self.rotations.len() {
            self.rotations.insert(idx, 0.0);
        }
        self.push_page_undo(PageOp::Inserted { idx });
        self.after_page_change(idx);
    }

    /// 删除当前页（至少保留一页）
		pub fn delete_current_page(&mut self) {
			let idx = self.current_page;

			let page_doc = {
				let Some(doc) = self.pdf_doc.as_mut() else { return; };
				let total = doc.pages().len() as usize;
				if total <= 1 || idx >= total {
					return;
				}

				// 只把要删的这一页拷进一个新的单页文档，作为撤销用的备份
				let Ok(mut tmp) = self.pdfium.create_new_pdf() else { return; };
				if tmp.pages_mut().copy_page_from_document(doc, idx as u16, 0).is_err() {
					return;
				}
				let Ok(page) = doc.pages().get(idx as u16) else { return; };
				if page.delete().is_err() {
					return;
				}
				tmp
			};

			let annos = self.annotations.remove(&idx);
			let rotation = if idx < self.rotations.len() {
				self.rotations.remove(idx)
			} else {
				0.0
			};
			self.shift_annotations_down(idx);

			self.push_page_undo(PageOp::Deleted { idx, page_doc, annos, rotation });
			self.after_page_change(idx);
		}
		/// 撤销最近一次页面操作（插入空白页 / 删除页）
		pub fn undo_page_op(&mut self) {
			let Some(op) = self.page_undo.pop() else { return; };

			match op {
				PageOp::Inserted { idx } => {
					{
						let Some(doc) = self.pdf_doc.as_mut() else { return; };
                    let total = doc.pages().len() as usize;
                    if idx >= total || total <= 1 {
                        return;
                    }
										let Ok(page) = doc.pages().get(idx as u16) else { return; };
										if page.delete().is_err() {
											return;
										}
                }
                self.annotations.remove(&idx); // 空白页上后来画的笔迹随页一起去掉
                self.shift_annotations_down(idx);
                if idx < self.rotations.len() {
                    self.rotations.remove(idx);
                }
                self.after_page_change(idx.saturating_sub(1));
            }
				PageOp::Deleted { idx, page_doc, annos, rotation } => {
								{
									let Some(doc) = self.pdf_doc.as_mut() else { return; };
									let total = doc.pages().len() as u16;
									let dest = (idx as u16).min(total); // 删的是最后一页时，dest == total，即追加到末尾
									if doc.pages_mut().copy_page_from_document(&page_doc, 0, dest).is_err() {
										return;
									}
								}

								self.shift_annotations_up(idx);
								if let Some(a) = annos {
									self.annotations.insert(idx, a);
								}
								if idx <= self.rotations.len() {
									self.rotations.insert(idx, rotation);
								}
								self.after_page_change(idx);
				}
        }
    }
}

//自动保存笔迹
#[derive(serde::Serialize)]
struct NotesFileRef<'a> {
    version: u32,
    pdf_path: &'a str,
    page_count: usize,
    annotations: &'a BTreeMap<usize, Vec<Annotation>>,
}

#[derive(serde::Deserialize)]
#[allow(dead_code)]
struct NotesFileOwned {
    version: u32,
    #[serde(default)]
    pdf_path: String,
    page_count: usize,
    annotations: BTreeMap<usize, Vec<Annotation>>,
}

fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
fn now_secs() -> f64 {
    use std::sync::OnceLock;
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}
fn notes_file_path(pdf_path: &std::path::Path) -> std::path::PathBuf {
    let key = pdf_path.canonicalize().unwrap_or_else(|_| pdf_path.to_path_buf());
    let mut dir = dirs::data_dir().unwrap_or_else(std::env::temp_dir);
    dir.push("vectorsnap");
    dir.push("notes");
    let _ = std::fs::create_dir_all(&dir);
    dir.join(format!("{:016x}.json", fnv1a(&key.to_string_lossy())))
}

impl PdfApp {
    /// 笔迹有改动时调用（每次调用都会重置 2 秒防抖计时）
    //pub fn mark_notes_dirty(&mut self) {
		//	if !self.config.auto_save_notes {
		//		return; // 开关关闭：不标记，也就不会触发保存
		//	}
    //    self.notes_dirty = true;
    //    self.notes_dirty_since = self.ctx.input(|i| i.time);
    //    self.ctx.request_repaint_after(std::time::Duration::from_secs(2));
    //}
	pub fn mark_notes_dirty(&mut self) {
        if !self.config.auto_save_notes {
            return;
        }
        self.notes_dirty = true;
        self.notes_dirty_since = now_secs();
    }

    /// 在 update() 开头每帧调用：空闲够久就落盘
    //pub fn autosave_notes_tick(&mut self, ctx: &egui::Context) {
    //    if !self.notes_dirty {
    //        return;
    //    }
    //    let now = ctx.input(|i| i.time);
    //    let drawing = ctx.input(|i| i.pointer.any_down());
    //    if !drawing && now - self.notes_dirty_since >= 2.0 {
    //        self.flush_notes();
    //    } else {
    //        ctx.request_repaint_after(std::time::Duration::from_millis(500));
    //    }
    //}
	pub fn autosave_notes_tick(&mut self, ctx: &egui::Context) {
		// 加载笔迹时产生的提示，在这里转成 toast
		if let Some(msg) = self.notes_toast.take() {
			self.mark_msg = Some((msg, ctx.input(|i| i.time)));
			ctx.request_repaint();
		}

		if !self.notes_dirty {
			return;
		}
		let idle = now_secs() - self.notes_dirty_since;
		let drawing = ctx.input(|i| i.pointer.any_down());
		if !drawing && idle >= 2.0 {
			self.flush_notes();
		} else {
			ctx.request_repaint_after(std::time::Duration::from_millis(500));
		}
	}

    /// 立即保存（切换文件、关闭、退出时调用）
    pub fn flush_notes(&mut self) {
			if !self.config.auto_save_notes {
				self.notes_dirty = false;
				return;
			}
        if !self.notes_dirty {
            return;
        }
        self.notes_dirty = false;

        let res: Option<std::io::Result<()>> = {
            let (Some(path), Some(doc)) = (self.pdf_path.as_ref(), self.pdf_doc.as_ref()) else {
                return;
            };
            let file = notes_file_path(path);

            if self.annotations.is_empty() {
                let _ = std::fs::remove_file(&file); // 没有笔迹就不留文件
                None
            } else {
                let path_str = path.to_string_lossy().into_owned();
                let data = NotesFileRef {
                    version: 1,
                    pdf_path: &path_str,
                    page_count: doc.pages().len() as usize,
                    annotations: &self.annotations,
                };
                let tmp = file.with_extension("json.tmp");
                Some((|| -> std::io::Result<()> {
                    let mut w = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
                    serde_json::to_writer(&mut w, &data).map_err(std::io::Error::from)?;
                    w.flush()?;
                    drop(w);
                    std::fs::rename(&tmp, &file)
                })())
            }
        };

        if let Some(Err(e)) = res {
            eprintln!("❌ 保存笔迹失败: {}", e);
            self.mark_notes_dirty(); // 2 秒后重试
        }
    }

    /// 打开新 PDF 后调用，读取之前保存的笔迹
    //pub fn load_notes(&mut self, path: &std::path::Path, page_count: usize) {
		//	if !self.config.auto_save_notes {
		//		return; // 关闭时也不恢复
		//	}
    //    let file = notes_file_path(path);
    //    let Ok(f) = std::fs::File::open(&file) else { return; };

    //    let now = self.ctx.input(|i| i.time);
    //    match serde_json::from_reader::<_, NotesFileOwned>(std::io::BufReader::new(f)) {
    //        Ok(n) if n.page_count == page_count => {
    //            self.annotations = n.annotations;
    //            self.mark_msg = Some(("已恢复上次的笔迹".to_string(), now));
    //        }
    //        other => {
    //            // 页数不一致或文件损坏：不加载，备份旧文件，避免被后续自动保存覆盖
    //            let _ = std::fs::copy(&file, file.with_extension("json.bak"));
    //            let reason = if other.is_ok() { "页数已变化" } else { "文件无法解析" };
    //            eprintln!("⚠ 未加载笔迹（{}），旧文件已备份为 .bak", reason);
    //            self.mark_msg = Some((format!("笔迹未加载（{}），已备份", reason), now));
    //        }
    //    }
    //}
		pub fn load_notes(&mut self, path: &std::path::Path, page_count: usize) {
			if !self.config.auto_save_notes {
				return;
			}
			let file = notes_file_path(path);
			let Ok(f) = std::fs::File::open(&file) else { return; };

			match serde_json::from_reader::<_, NotesFileOwned>(std::io::BufReader::new(f)) {
				Ok(n) if n.page_count == page_count => {
					self.annotations = n.annotations;
					self.notes_toast = Some("已恢复上次的笔迹".to_string());
				}
				other => {
					let _ = std::fs::copy(&file, file.with_extension("json.bak"));
					let reason = if other.is_ok() { "页数已变化" } else { "文件无法解析" };
					eprintln!("⚠ 未加载笔迹（{}），旧文件已备份为 .bak", reason);
					self.notes_toast = Some(format!("笔迹未加载（{}），已备份", reason));
				}
			}
		}
}
