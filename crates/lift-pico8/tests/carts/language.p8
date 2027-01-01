pico-8 cartridge // http://www.pico-8.com
version 42
__lua__
-- exercises the language; every line printed is checked
local n=0
function check(name,got,want)
 n+=1
 if tostr(got)!=tostr(want) then
  printh("FAIL "..name..": "..tostr(got).." want "..tostr(want))
 end
end

check("add",1+2*3,7)
check("frac",7/2,3.5)
check("idiv",7\2,3)
check("mod",-7%3,2)
check("pow",2^10,1024)
check("div0",1/0>32767,true)
check("wrap",32767+1,-32768)
check("hex",0x10.8,16.5)
check("bin",0b101,5)
check("bits",(5&3)|(8^^1),9)
check("shift",1<<4>>>2,4)
check("cmp",1<2 and "y" or "n","y")
check("concat","a"..1 ..2,"a12")
check("len",#"hello",5)
check("sub",sub("hello",2,3),"el")
check("index",("abc")[2],"b")

local x=5 x+=2 x*=3 x-=1 x\=2
check("compound",x,10)
local s="a" s..="b"
check("concat=",s,"ab")
if (x==10) x=11
check("short if",x,11)
if (x==0) x=1 else x=2
check("short else",x,2)
while (x<5) x+=1
check("short while",x,5)
check("ne",x~=5,false)

-- closures keep their own cells
local fs={}
for i=1,3 do fs[i]=function() i+=10 return i end end
check("closure",fs[1]()+fs[2]()+fs[3](),36)
check("closure again",fs[1](),21)
local function fact(k) if k<=1 then return 1 end return k*fact(k-1) end
check("recursion",fact(5),120)

local function three() return 1,2,3 end
local a,b,c,d=three()
check("multi",a+b+c,6)
check("multi nil",d,nil)
local t={three(),three()}
check("spread",#t,4)
check("paren",#{(three())},1)
local function va(...) local p,q=... return select("#",...),p,q,{...} end
local cnt,p,q,all_=va(4,5,6)
check("varargs",cnt*100+p*10+q,345)
check("varargs table",#all_,3)

local list={}
for i=1,5 do add(list,i) end
for v in all(list) do if v%2==1 then del(list,v) end end
check("all+del",#list,2)
check("deli",deli(list,1),2)
local sum=0
foreach({1,2,3},function(v) sum+=v end)
check("foreach",sum,6)
sum=0
for k,v in pairs({a=1,b=2,c=3,10}) do sum+=v end
check("pairs",sum,16)
for i,v in ipairs({4,5}) do sum+=i*v end
check("ipairs",sum,30)
for i=10,1,-3 do sum+=i end
check("for step",sum,52)
for i=32766,32767 do sum+=1 end
for i=-"1","1" do sum+=0 end
check("for limit",sum,54)

local v={}
v.__index=v
v.__add=function(l,r) return setmetatable({x=l.x+r.x},v) end
v.get=function(self) return self.x end
function v.new(x) return setmetatable({x=x},v) end
function v:double() return self.x*2 end
check("meta",(v.new(1)+v.new(2)):get(),3)
check("method",v.new(4):double(),8)

for e in all({{y=1}}) do
 local function f(_ENV) y+=1 end
 f(e)
 check("env",e.y,2)
end

local co=cocreate(function(a)
 local b=yield(a+1)
 for i=1,3 do yield(b+i) end
end)
local _,r=coresume(co,1)
check("yield",r,2)
_,r=coresume(co,10)
check("resume value",r,11)
coresume(co) coresume(co) coresume(co)
check("dead",costatus(co),"dead")

for i=1,3 do
 if (i==2) goto skip
 sum+=100
 ::skip::
end
check("goto",sum,254)

do
 glob=1
 local item=setmetatable({id=2},{__index=_ENV})
 local _ENV,g=item,_ENV
 twice=id*g.glob+glob
 g.check("env global",item.twice,3)
end
check("flr",flr(-1.5),-2)
check("ceil",ceil(1.2),2)
check("sin",sin(0.25),-1)
check("cos",cos(0.5),-1)
check("atan2",atan2(0,-1),0.25)
check("sqrt",sqrt(16),4)
check("mid",mid(5,1,3),3)
check("split",split("1,2,x")[2]+1,3)
check("tonum",tonum("0x10"),16)
check("trailing newline",split("1|0.5\n","|")[2]*2,1)
check("chr",chr(ord("a")),"a")
check("type",type({}),"table")
poke4(0x4300,1234.5)
check("peek",peek4(0x4300),1234.5)
check("peek op",@0x4300,peek(0x4300))
check("glyph",⬅️+❎,5)
check("unpack",select("#",unpack({1,2,3})),3)

-- rom data
check("sget",sget(1,0),2)
check("mget",mget(1,0),3)
check("fget",fget(1),7)

-- drawing
cls(1)
rectfill(0,0,9,9,8)
check("pget",pget(5,5),8)
check("pget outside",pget(20,20),1)
camera(-10,0) pset(0,0,9) camera()
check("camera",pget(10,0),9)
pal(2,12) spr(0,40,40) pal()
check("spr pal",pget(41,40),12)
print("hi",60,60,7)
check("print",pget(60,60),7)

-- enough garbage to be collected several times
local keep={}
for f=1,40 do
 for i=1,2000 do
  local g={i,tostr(i).."x",function() return i end}
  if (i%500==0) add(keep,g)
 end
 flip()
end
local ok=true
for g in all(keep) do ok=ok and g[2]==g[1].."x" and g[3]()==g[1] end
check("gc",ok,true)
check("gc co",costatus(co),"dead")
printh("checked "..n)
__gfx__
0200000000000000
__gff__
0007
__map__
0003
