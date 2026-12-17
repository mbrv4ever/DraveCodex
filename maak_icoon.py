import cairocffi as cairo, math
from PIL import Image
S=512
sf=cairo.ImageSurface(cairo.FORMAT_ARGB32,S,S); c=cairo.Context(sf)
def rr(x,y,w,h,r):
    c.new_sub_path(); c.arc(x+w-r,y+r,r,-math.pi/2,0); c.arc(x+w-r,y+h-r,r,0,math.pi/2)
    c.arc(x+r,y+h-r,r,math.pi/2,math.pi); c.arc(x+r,y+r,r,math.pi,1.5*math.pi); c.close_path()
# achtergrond
g=cairo.LinearGradient(0,0,0,S); g.add_color_stop_rgb(0,0.11,0.14,0.20); g.add_color_stop_rgb(1,0.05,0.05,0.07)
rr(8,8,S-16,S-16,96); c.set_source(g); c.fill_preserve(); c.set_source_rgb(0.27,0.40,0.55); c.set_line_width(8); c.stroke()
# boek: twee bladzijden
cx=S/2; top=130; bot=400
def blad(side):
    c.new_path()
    if side<0:
        c.move_to(cx,top+18); c.curve_to(cx-60,top-10,cx-150,top-6,cx-196,top+14)
        c.line_to(cx-196,bot-14); c.curve_to(cx-150,bot-34,cx-60,bot-38,cx,bot-4)
    else:
        c.move_to(cx,top+18); c.curve_to(cx+60,top-10,cx+150,top-6,cx+196,top+14)
        c.line_to(cx+196,bot-14); c.curve_to(cx+150,bot-34,cx+60,bot-38,cx,bot-4)
    c.close_path()
# kaft/dikte
c.save(); c.translate(0,14)
for sd in (-1,1):
    blad(sd); c.set_source_rgb(0.30,0.48,0.66); c.fill()
c.restore()
for sd in (-1,1):
    blad(sd); pg=cairo.LinearGradient(cx+sd*196,0,cx,0); pg.add_color_stop_rgb(0,0.96,0.96,0.97); pg.add_color_stop_rgb(1,0.80,0.82,0.86)
    c.set_source(pg); c.fill()
# rug
c.set_source_rgb(0.45,0.47,0.52); c.set_line_width(4); c.move_to(cx,top+18); c.line_to(cx,bot-4); c.stroke()
# tekstregels links
c.set_source_rgb(0.42,0.45,0.52); c.set_line_width(9); c.set_line_cap(cairo.LINE_CAP_ROUND)
for i,y in enumerate(range(top+58,bot-50,34)):
    w=120 if i%3!=2 else 80
    c.move_to(cx-160,y+ (0)); c.line_to(cx-160+w,y-6); c.stroke()
# schakel (link) rechts
c.save(); c.translate(cx+98,(top+bot)/2-6); c.rotate(-0.6)
c.set_source_rgb(0.30,0.55,0.82); c.set_line_width(18)
rr(-62,-24,78,48,24); c.stroke()
rr(-16,-24,78,48,24); c.stroke()
c.restore()
# leeslint
c.set_source_rgb(0.85,0.66,0.25)
c.move_to(cx+150,top+4); c.line_to(cx+178,top+6); c.line_to(cx+178,bot+40); c.line_to(cx+164,bot+26); c.line_to(cx+150,bot+40); c.close_path(); c.fill()
sf.write_to_png('assets/icon512.png')
im=Image.open('assets/icon512.png').convert('RGBA')
im.resize((256,256),Image.LANCZOS).save('assets/icon256.png')
im.resize((128,128),Image.LANCZOS).save('assets/icon128.png')
im.save('assets/icon.ico',format='ICO',sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128),(256,256)])
