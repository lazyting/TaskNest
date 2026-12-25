/** 自定义背景图导入：校验格式，超大/超分辨率图片在前端等比缩放并压缩为 data URL */

const ALLOWED_TYPES = ['image/png', 'image/jpeg', 'image/webp', 'image/bmp']
const MAX_DIMENSION = 2560
/** 原始文件上限（压缩前） */
const MAX_INPUT_BYTES = 30 * 1024 * 1024
/** 发送给后端的 data URL 字符数上限（对应解码后约 8 MB） */
const MAX_DATA_URL_CHARS = 11_000_000

function readFileAsDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result ?? ''))
    reader.onerror = () => reject(new Error('读取图片文件失败'))
    reader.readAsDataURL(file)
  })
}

function loadImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image()
    img.onload = () => resolve(img)
    img.onerror = () => reject(new Error('无法解析图片，请更换其他图片'))
    img.src = src
  })
}

export async function readImageAsDataUrl(file: File): Promise<string> {
  if (!ALLOWED_TYPES.includes(file.type)) {
    throw new Error('仅支持 PNG、JPG、WebP、BMP 格式的图片')
  }
  if (file.size > MAX_INPUT_BYTES) {
    throw new Error('图片文件过大，请选择 30 MB 以内的图片')
  }
  const rawUrl = await readFileAsDataUrl(file)
  const img = await loadImage(rawUrl)
  const maxSide = Math.max(img.naturalWidth, img.naturalHeight)
  // 分辨率和体积都合适时直接使用原图，保留原始画质与透明通道
  if (maxSide <= MAX_DIMENSION && rawUrl.length <= MAX_DATA_URL_CHARS) {
    return rawUrl
  }

  const scale = maxSide > MAX_DIMENSION ? MAX_DIMENSION / maxSide : 1
  const width = Math.max(1, Math.round(img.naturalWidth * scale))
  const height = Math.max(1, Math.round(img.naturalHeight * scale))
  const canvas = document.createElement('canvas')
  canvas.width = width
  canvas.height = height
  const ctx = canvas.getContext('2d')
  if (!ctx) throw new Error('浏览器不支持图片处理')
  ctx.drawImage(img, 0, 0, width, height)

  const keepAlpha = file.type === 'image/png' || file.type === 'image/webp'
  let out = canvas.toDataURL('image/webp', 0.9)
  if (!out.startsWith('data:image/webp')) {
    // 不支持 WebP 编码时回退：有透明通道用 PNG，否则用 JPEG
    out = keepAlpha ? canvas.toDataURL('image/png') : canvas.toDataURL('image/jpeg', 0.88)
  }
  if (out.length > MAX_DATA_URL_CHARS) {
    out = canvas.toDataURL('image/jpeg', 0.85)
  }
  if (out.length > MAX_DATA_URL_CHARS) {
    throw new Error('图片压缩后仍然过大，请更换更小的图片')
  }
  return out
}
