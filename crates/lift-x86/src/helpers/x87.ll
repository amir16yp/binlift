; ModuleID = 'x87.c'
source_filename = "x87.c"
target datalayout = "e-m:o-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-n32:64-S128-Fn32"
target triple = "arm64-apple-macosx27.2.0"

%struct.Register = type { i64, i16, [3 x i16] }
%struct.Fpu = type { [8 x %struct.Register], i16, i16, i8, i8, i16, i8 }

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define i32 @x87_fast(ptr noundef %0, i32 noundef %1, i64 noundef %2, ptr noundef %3) #0 {
  %5 = alloca i32, align 4
  %6 = alloca ptr, align 8
  %7 = alloca i32, align 4
  %8 = alloca i64, align 8
  %9 = alloca ptr, align 8
  %10 = alloca i32, align 4
  %11 = alloca i32, align 4
  %12 = alloca i32, align 4
  %13 = alloca i32, align 4
  %14 = alloca i32, align 4
  %15 = alloca double, align 8
  %16 = alloca double, align 8
  %17 = alloca i32, align 4
  %18 = alloca i32, align 4
  %19 = alloca i32, align 4
  %20 = alloca i64, align 8
  %21 = alloca float, align 4
  %22 = alloca i32, align 4
  %23 = alloca i32, align 4
  %24 = alloca i32, align 4
  %25 = alloca %struct.Register, align 8
  %26 = alloca i32, align 4
  %27 = alloca i32, align 4
  %28 = alloca %struct.Register, align 8
  %29 = alloca %struct.Register, align 8
  %30 = alloca i32, align 4
  %31 = alloca i32, align 4
  %32 = alloca double, align 8
  store ptr %0, ptr %6, align 8, !tbaa !6
  store i32 %1, ptr %7, align 4, !tbaa !10
  store i64 %2, ptr %8, align 8, !tbaa !12
  store ptr %3, ptr %9, align 8, !tbaa !14
  call void @llvm.lifetime.start.p0(i64 4, ptr %10) #4
  %33 = load i32, ptr %7, align 4, !tbaa !10
  %34 = lshr i32 %33, 8
  store i32 %34, ptr %10, align 4, !tbaa !10
  call void @llvm.lifetime.start.p0(i64 4, ptr %11) #4
  %35 = load i32, ptr %7, align 4, !tbaa !10
  %36 = and i32 %35, 255
  store i32 %36, ptr %11, align 4, !tbaa !10
  call void @llvm.lifetime.start.p0(i64 4, ptr %12) #4
  %37 = load i32, ptr %11, align 4, !tbaa !10
  %38 = lshr i32 %37, 3
  %39 = and i32 %38, 7
  store i32 %39, ptr %12, align 4, !tbaa !10
  call void @llvm.lifetime.start.p0(i64 4, ptr %13) #4
  %40 = load i32, ptr %11, align 4, !tbaa !10
  %41 = and i32 %40, 7
  store i32 %41, ptr %13, align 4, !tbaa !10
  call void @llvm.lifetime.start.p0(i64 4, ptr %14) #4
  %42 = load ptr, ptr %6, align 8, !tbaa !6
  %43 = call i32 @precision(ptr noundef %42)
  store i32 %43, ptr %14, align 4, !tbaa !10
  call void @llvm.lifetime.start.p0(i64 8, ptr %15) #4
  call void @llvm.lifetime.start.p0(i64 8, ptr %16) #4
  call void @llvm.lifetime.start.p0(i64 4, ptr %17) #4
  call void @llvm.lifetime.start.p0(i64 4, ptr %18) #4
  %44 = load ptr, ptr %9, align 8, !tbaa !14
  store i64 0, ptr %44, align 8, !tbaa !12
  %45 = load i32, ptr %7, align 4, !tbaa !10
  %46 = icmp eq i32 %45, 57312
  br i1 %46, label %47, label %55

47:                                               ; preds = %4
  %48 = load ptr, ptr %6, align 8, !tbaa !6
  %49 = getelementptr inbounds nuw %struct.Fpu, ptr %48, i32 0, i32 6
  store i8 0, ptr %49, align 8, !tbaa !16
  %50 = load ptr, ptr %6, align 8, !tbaa !6
  %51 = getelementptr inbounds nuw %struct.Fpu, ptr %50, i32 0, i32 2
  %52 = load i16, ptr %51, align 2, !tbaa !19
  %53 = zext i16 %52 to i64
  %54 = load ptr, ptr %9, align 8, !tbaa !14
  store i64 %53, ptr %54, align 8, !tbaa !12
  store i32 1, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

55:                                               ; preds = %4
  %56 = load i32, ptr %11, align 4, !tbaa !10
  %57 = icmp ult i32 %56, 192
  br i1 %57, label %58, label %374

58:                                               ; preds = %55
  %59 = load i32, ptr %10, align 4, !tbaa !10
  %60 = icmp eq i32 %59, 216
  br i1 %60, label %70, label %61

61:                                               ; preds = %58
  %62 = load i32, ptr %10, align 4, !tbaa !10
  %63 = icmp eq i32 %62, 218
  br i1 %63, label %70, label %64

64:                                               ; preds = %61
  %65 = load i32, ptr %10, align 4, !tbaa !10
  %66 = icmp eq i32 %65, 220
  br i1 %66, label %70, label %67

67:                                               ; preds = %64
  %68 = load i32, ptr %10, align 4, !tbaa !10
  %69 = icmp eq i32 %68, 222
  br i1 %69, label %70, label %147

70:                                               ; preds = %67, %64, %61, %58
  %71 = load i32, ptr %14, align 4, !tbaa !10
  %72 = icmp ne i32 %71, 0
  br i1 %72, label %74, label %73

73:                                               ; preds = %70
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

74:                                               ; preds = %70
  %75 = load i32, ptr %10, align 4, !tbaa !10
  %76 = icmp eq i32 %75, 216
  br i1 %76, label %77, label %84

77:                                               ; preds = %74
  %78 = load i64, ptr %8, align 8, !tbaa !12
  %79 = trunc i64 %78 to i32
  %80 = call i32 @normal32(i32 noundef %79, ptr noundef %16)
  %81 = icmp ne i32 %80, 0
  br i1 %81, label %83, label %82

82:                                               ; preds = %77
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

83:                                               ; preds = %77
  br label %107

84:                                               ; preds = %74
  %85 = load i32, ptr %10, align 4, !tbaa !10
  %86 = icmp eq i32 %85, 220
  br i1 %86, label %87, label %93

87:                                               ; preds = %84
  %88 = load i64, ptr %8, align 8, !tbaa !12
  %89 = call i32 @normal64(i64 noundef %88, ptr noundef %16)
  %90 = icmp ne i32 %89, 0
  br i1 %90, label %92, label %91

91:                                               ; preds = %87
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

92:                                               ; preds = %87
  br label %106

93:                                               ; preds = %84
  %94 = load i32, ptr %10, align 4, !tbaa !10
  %95 = icmp eq i32 %94, 218
  br i1 %95, label %96, label %100

96:                                               ; preds = %93
  %97 = load i64, ptr %8, align 8, !tbaa !12
  %98 = trunc i64 %97 to i32
  %99 = sitofp i32 %98 to double
  br label %104

100:                                              ; preds = %93
  %101 = load i64, ptr %8, align 8, !tbaa !12
  %102 = trunc i64 %101 to i16
  %103 = sitofp i16 %102 to double
  br label %104

104:                                              ; preds = %100, %96
  %105 = phi double [ %99, %96 ], [ %103, %100 ]
  store double %105, ptr %16, align 8, !tbaa !20
  br label %106

106:                                              ; preds = %104, %92
  br label %107

107:                                              ; preds = %106, %83
  %108 = load i32, ptr %12, align 4, !tbaa !10
  %109 = icmp eq i32 %108, 2
  br i1 %109, label %113, label %110

110:                                              ; preds = %107
  %111 = load i32, ptr %12, align 4, !tbaa !10
  %112 = icmp eq i32 %111, 3
  br i1 %112, label %113, label %129

113:                                              ; preds = %110, %107
  %114 = load ptr, ptr %6, align 8, !tbaa !6
  %115 = call i32 @get(ptr noundef %114, i32 noundef 0, i32 noundef 53, ptr noundef %15)
  %116 = icmp ne i32 %115, 0
  br i1 %116, label %118, label %117

117:                                              ; preds = %113
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

118:                                              ; preds = %113
  %119 = load ptr, ptr %6, align 8, !tbaa !6
  %120 = load i32, ptr %7, align 4, !tbaa !10
  call void @begin(ptr noundef %119, i32 noundef %120)
  %121 = load ptr, ptr %6, align 8, !tbaa !6
  %122 = load double, ptr %15, align 8, !tbaa !20
  %123 = load double, ptr %16, align 8, !tbaa !20
  call void @compare(ptr noundef %121, double noundef %122, double noundef %123)
  %124 = load i32, ptr %12, align 4, !tbaa !10
  %125 = icmp eq i32 %124, 3
  br i1 %125, label %126, label %128

126:                                              ; preds = %118
  %127 = load ptr, ptr %6, align 8, !tbaa !6
  call void @pop(ptr noundef %127)
  br label %128

128:                                              ; preds = %126, %118
  store i32 1, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

129:                                              ; preds = %110
  %130 = load double, ptr %16, align 8, !tbaa !20
  %131 = call i64 @to_bits(double noundef %130)
  %132 = load i32, ptr %14, align 4, !tbaa !10
  %133 = sub i32 53, %132
  %134 = zext i32 %133 to i64
  %135 = shl i64 1, %134
  %136 = sub i64 %135, 1
  %137 = and i64 %131, %136
  %138 = icmp ne i64 %137, 0
  br i1 %138, label %139, label %140

139:                                              ; preds = %129
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

140:                                              ; preds = %129
  %141 = load ptr, ptr %6, align 8, !tbaa !6
  %142 = load i32, ptr %7, align 4, !tbaa !10
  %143 = load i32, ptr %12, align 4, !tbaa !10
  %144 = load double, ptr %16, align 8, !tbaa !20
  %145 = load i32, ptr %14, align 4, !tbaa !10
  %146 = call i32 @arithmetic(ptr noundef %141, i32 noundef %142, i32 noundef %143, i32 noundef 0, double noundef %144, i32 noundef %145, i32 noundef 0)
  store i32 %146, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

147:                                              ; preds = %67
  %148 = load i32, ptr %10, align 4, !tbaa !10
  %149 = icmp eq i32 %148, 217
  br i1 %149, label %150, label %153

150:                                              ; preds = %147
  %151 = load i32, ptr %12, align 4, !tbaa !10
  %152 = icmp eq i32 %151, 0
  br i1 %152, label %159, label %153

153:                                              ; preds = %150, %147
  %154 = load i32, ptr %10, align 4, !tbaa !10
  %155 = icmp eq i32 %154, 221
  br i1 %155, label %156, label %181

156:                                              ; preds = %153
  %157 = load i32, ptr %12, align 4, !tbaa !10
  %158 = icmp eq i32 %157, 0
  br i1 %158, label %159, label %181

159:                                              ; preds = %156, %150
  %160 = load ptr, ptr %6, align 8, !tbaa !6
  %161 = call i32 @room(ptr noundef %160)
  %162 = icmp ne i32 %161, 0
  br i1 %162, label %163, label %175

163:                                              ; preds = %159
  %164 = load i32, ptr %10, align 4, !tbaa !10
  %165 = icmp eq i32 %164, 217
  br i1 %165, label %166, label %171

166:                                              ; preds = %163
  %167 = load i64, ptr %8, align 8, !tbaa !12
  %168 = trunc i64 %167 to i32
  %169 = call i32 @normal32(i32 noundef %168, ptr noundef %15)
  %170 = icmp ne i32 %169, 0
  br i1 %170, label %176, label %175

171:                                              ; preds = %163
  %172 = load i64, ptr %8, align 8, !tbaa !12
  %173 = call i32 @normal64(i64 noundef %172, ptr noundef %15)
  %174 = icmp ne i32 %173, 0
  br i1 %174, label %176, label %175

175:                                              ; preds = %171, %166, %159
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

176:                                              ; preds = %171, %166
  %177 = load ptr, ptr %6, align 8, !tbaa !6
  %178 = load i32, ptr %7, align 4, !tbaa !10
  call void @begin(ptr noundef %177, i32 noundef %178)
  %179 = load ptr, ptr %6, align 8, !tbaa !6
  %180 = load double, ptr %15, align 8, !tbaa !20
  call void @push(ptr noundef %179, double noundef %180)
  store i32 1, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

181:                                              ; preds = %156, %153
  %182 = load i32, ptr %10, align 4, !tbaa !10
  %183 = icmp eq i32 %182, 219
  br i1 %183, label %184, label %187

184:                                              ; preds = %181
  %185 = load i32, ptr %12, align 4, !tbaa !10
  %186 = icmp eq i32 %185, 0
  br i1 %186, label %196, label %187

187:                                              ; preds = %184, %181
  %188 = load i32, ptr %10, align 4, !tbaa !10
  %189 = icmp eq i32 %188, 223
  br i1 %189, label %190, label %233

190:                                              ; preds = %187
  %191 = load i32, ptr %12, align 4, !tbaa !10
  %192 = icmp eq i32 %191, 0
  br i1 %192, label %196, label %193

193:                                              ; preds = %190
  %194 = load i32, ptr %12, align 4, !tbaa !10
  %195 = icmp eq i32 %194, 5
  br i1 %195, label %196, label %233

196:                                              ; preds = %193, %190, %184
  call void @llvm.lifetime.start.p0(i64 8, ptr %20) #4
  %197 = load i32, ptr %10, align 4, !tbaa !10
  %198 = icmp eq i32 %197, 219
  br i1 %198, label %199, label %203

199:                                              ; preds = %196
  %200 = load i64, ptr %8, align 8, !tbaa !12
  %201 = trunc i64 %200 to i32
  %202 = sext i32 %201 to i64
  br label %214

203:                                              ; preds = %196
  %204 = load i32, ptr %12, align 4, !tbaa !10
  %205 = icmp eq i32 %204, 0
  br i1 %205, label %206, label %210

206:                                              ; preds = %203
  %207 = load i64, ptr %8, align 8, !tbaa !12
  %208 = trunc i64 %207 to i16
  %209 = sext i16 %208 to i64
  br label %212

210:                                              ; preds = %203
  %211 = load i64, ptr %8, align 8, !tbaa !12
  br label %212

212:                                              ; preds = %210, %206
  %213 = phi i64 [ %209, %206 ], [ %211, %210 ]
  br label %214

214:                                              ; preds = %212, %199
  %215 = phi i64 [ %202, %199 ], [ %213, %212 ]
  store i64 %215, ptr %20, align 8, !tbaa !12
  %216 = load ptr, ptr %6, align 8, !tbaa !6
  %217 = call i32 @room(ptr noundef %216)
  %218 = icmp ne i32 %217, 0
  br i1 %218, label %219, label %225

219:                                              ; preds = %214
  %220 = load i64, ptr %20, align 8, !tbaa !12
  %221 = icmp sgt i64 %220, 9007199254740992
  br i1 %221, label %225, label %222

222:                                              ; preds = %219
  %223 = load i64, ptr %20, align 8, !tbaa !12
  %224 = icmp slt i64 %223, -9007199254740992
  br i1 %224, label %225, label %226

225:                                              ; preds = %222, %219, %214
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %232

226:                                              ; preds = %222
  %227 = load ptr, ptr %6, align 8, !tbaa !6
  %228 = load i32, ptr %7, align 4, !tbaa !10
  call void @begin(ptr noundef %227, i32 noundef %228)
  %229 = load ptr, ptr %6, align 8, !tbaa !6
  %230 = load i64, ptr %20, align 8, !tbaa !12
  %231 = sitofp i64 %230 to double
  call void @push(ptr noundef %229, double noundef %231)
  store i32 1, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %232

232:                                              ; preds = %226, %225
  call void @llvm.lifetime.end.p0(i64 8, ptr %20) #4
  br label %791

233:                                              ; preds = %193, %187
  %234 = load i32, ptr %10, align 4, !tbaa !10
  %235 = icmp eq i32 %234, 217
  br i1 %235, label %236, label %279

236:                                              ; preds = %233
  %237 = load i32, ptr %12, align 4, !tbaa !10
  %238 = icmp eq i32 %237, 2
  br i1 %238, label %242, label %239

239:                                              ; preds = %236
  %240 = load i32, ptr %12, align 4, !tbaa !10
  %241 = icmp eq i32 %240, 3
  br i1 %241, label %242, label %279

242:                                              ; preds = %239, %236
  %243 = load ptr, ptr %6, align 8, !tbaa !6
  %244 = call i32 @get(ptr noundef %243, i32 noundef 0, i32 noundef 24, ptr noundef %15)
  %245 = icmp ne i32 %244, 0
  br i1 %245, label %247, label %246

246:                                              ; preds = %242
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

247:                                              ; preds = %242
  call void @llvm.lifetime.start.p0(i64 4, ptr %21) #4
  %248 = load double, ptr %15, align 8, !tbaa !20
  %249 = fptrunc double %248 to float
  store float %249, ptr %21, align 4, !tbaa !22
  %250 = load float, ptr %21, align 4, !tbaa !22
  %251 = fpext float %250 to double
  %252 = load double, ptr %15, align 8, !tbaa !20
  %253 = fcmp une double %251, %252
  br i1 %253, label %261, label %254

254:                                              ; preds = %247
  %255 = load double, ptr %15, align 8, !tbaa !20
  %256 = fcmp une double %255, 0.000000e+00
  br i1 %256, label %257, label %262

257:                                              ; preds = %254
  %258 = load double, ptr %15, align 8, !tbaa !20
  %259 = call double @llvm.fabs.f64(double %258)
  %260 = fcmp olt double %259, 0x3810000000000000
  br i1 %260, label %261, label %262

261:                                              ; preds = %257, %247
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %278

262:                                              ; preds = %257, %254
  %263 = load ptr, ptr %6, align 8, !tbaa !6
  %264 = load i32, ptr %7, align 4, !tbaa !10
  call void @begin(ptr noundef %263, i32 noundef %264)
  %265 = load double, ptr %15, align 8, !tbaa !20
  %266 = fcmp une double %265, 0.000000e+00
  br i1 %266, label %267, label %269

267:                                              ; preds = %262
  %268 = load ptr, ptr %6, align 8, !tbaa !6
  call void @finish(ptr noundef %268, i32 noundef 0, i32 noundef 0)
  br label %269

269:                                              ; preds = %267, %262
  call void @llvm.lifetime.start.p0(i64 4, ptr %22) #4
  call void @llvm.memcpy.p0.p0.i64(ptr align 4 %22, ptr align 4 %21, i64 4, i1 false)
  %270 = load i32, ptr %22, align 4, !tbaa !10
  %271 = zext i32 %270 to i64
  %272 = load ptr, ptr %9, align 8, !tbaa !14
  store i64 %271, ptr %272, align 8, !tbaa !12
  %273 = load i32, ptr %12, align 4, !tbaa !10
  %274 = icmp eq i32 %273, 3
  br i1 %274, label %275, label %277

275:                                              ; preds = %269
  %276 = load ptr, ptr %6, align 8, !tbaa !6
  call void @pop(ptr noundef %276)
  br label %277

277:                                              ; preds = %275, %269
  store i32 1, ptr %5, align 4
  store i32 1, ptr %19, align 4
  call void @llvm.lifetime.end.p0(i64 4, ptr %22) #4
  br label %278

278:                                              ; preds = %277, %261
  call void @llvm.lifetime.end.p0(i64 4, ptr %21) #4
  br label %791

279:                                              ; preds = %239, %233
  %280 = load i32, ptr %10, align 4, !tbaa !10
  %281 = icmp eq i32 %280, 221
  br i1 %281, label %282, label %309

282:                                              ; preds = %279
  %283 = load i32, ptr %12, align 4, !tbaa !10
  %284 = icmp eq i32 %283, 2
  br i1 %284, label %288, label %285

285:                                              ; preds = %282
  %286 = load i32, ptr %12, align 4, !tbaa !10
  %287 = icmp eq i32 %286, 3
  br i1 %287, label %288, label %309

288:                                              ; preds = %285, %282
  %289 = load ptr, ptr %6, align 8, !tbaa !6
  %290 = call i32 @get(ptr noundef %289, i32 noundef 0, i32 noundef 53, ptr noundef %15)
  %291 = icmp ne i32 %290, 0
  br i1 %291, label %293, label %292

292:                                              ; preds = %288
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

293:                                              ; preds = %288
  %294 = load ptr, ptr %6, align 8, !tbaa !6
  %295 = load i32, ptr %7, align 4, !tbaa !10
  call void @begin(ptr noundef %294, i32 noundef %295)
  %296 = load double, ptr %15, align 8, !tbaa !20
  %297 = fcmp une double %296, 0.000000e+00
  br i1 %297, label %298, label %300

298:                                              ; preds = %293
  %299 = load ptr, ptr %6, align 8, !tbaa !6
  call void @finish(ptr noundef %299, i32 noundef 0, i32 noundef 0)
  br label %300

300:                                              ; preds = %298, %293
  %301 = load double, ptr %15, align 8, !tbaa !20
  %302 = call i64 @to_bits(double noundef %301)
  %303 = load ptr, ptr %9, align 8, !tbaa !14
  store i64 %302, ptr %303, align 8, !tbaa !12
  %304 = load i32, ptr %12, align 4, !tbaa !10
  %305 = icmp eq i32 %304, 3
  br i1 %305, label %306, label %308

306:                                              ; preds = %300
  %307 = load ptr, ptr %6, align 8, !tbaa !6
  call void @pop(ptr noundef %307)
  br label %308

308:                                              ; preds = %306, %300
  store i32 1, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

309:                                              ; preds = %285, %279
  %310 = load i32, ptr %10, align 4, !tbaa !10
  %311 = icmp eq i32 %310, 219
  br i1 %311, label %318, label %312

312:                                              ; preds = %309
  %313 = load i32, ptr %10, align 4, !tbaa !10
  %314 = icmp eq i32 %313, 221
  br i1 %314, label %318, label %315

315:                                              ; preds = %312
  %316 = load i32, ptr %10, align 4, !tbaa !10
  %317 = icmp eq i32 %316, 223
  br i1 %317, label %318, label %324

318:                                              ; preds = %315, %312, %309
  %319 = load i32, ptr %12, align 4, !tbaa !10
  %320 = icmp uge i32 %319, 1
  br i1 %320, label %321, label %324

321:                                              ; preds = %318
  %322 = load i32, ptr %12, align 4, !tbaa !10
  %323 = icmp ule i32 %322, 3
  br i1 %323, label %330, label %324

324:                                              ; preds = %321, %318, %315
  %325 = load i32, ptr %10, align 4, !tbaa !10
  %326 = icmp eq i32 %325, 223
  br i1 %326, label %327, label %373

327:                                              ; preds = %324
  %328 = load i32, ptr %12, align 4, !tbaa !10
  %329 = icmp eq i32 %328, 7
  br i1 %329, label %330, label %373

330:                                              ; preds = %327, %321
  call void @llvm.lifetime.start.p0(i64 4, ptr %23) #4
  %331 = load i32, ptr %12, align 4, !tbaa !10
  %332 = icmp eq i32 %331, 7
  br i1 %332, label %333, label %334

333:                                              ; preds = %330
  br label %345

334:                                              ; preds = %330
  %335 = load i32, ptr %10, align 4, !tbaa !10
  %336 = icmp eq i32 %335, 219
  br i1 %336, label %337, label %338

337:                                              ; preds = %334
  br label %343

338:                                              ; preds = %334
  %339 = load i32, ptr %10, align 4, !tbaa !10
  %340 = icmp eq i32 %339, 221
  %341 = zext i1 %340 to i64
  %342 = select i1 %340, i32 64, i32 16
  br label %343

343:                                              ; preds = %338, %337
  %344 = phi i32 [ 32, %337 ], [ %342, %338 ]
  br label %345

345:                                              ; preds = %343, %333
  %346 = phi i32 [ 64, %333 ], [ %344, %343 ]
  store i32 %346, ptr %23, align 4, !tbaa !10
  %347 = load ptr, ptr %6, align 8, !tbaa !6
  %348 = call i32 @get(ptr noundef %347, i32 noundef 0, i32 noundef 53, ptr noundef %15)
  %349 = icmp ne i32 %348, 0
  br i1 %349, label %350, label %360

350:                                              ; preds = %345
  %351 = load ptr, ptr %6, align 8, !tbaa !6
  %352 = load double, ptr %15, align 8, !tbaa !20
  %353 = load i32, ptr %23, align 4, !tbaa !10
  %354 = load i32, ptr %12, align 4, !tbaa !10
  %355 = icmp eq i32 %354, 1
  %356 = zext i1 %355 to i32
  %357 = load ptr, ptr %9, align 8, !tbaa !14
  %358 = call i32 @to_integer(ptr noundef %351, double noundef %352, i32 noundef %353, i32 noundef %356, ptr noundef %357, ptr noundef %17, ptr noundef %18)
  %359 = icmp ne i32 %358, 0
  br i1 %359, label %361, label %360

360:                                              ; preds = %350, %345
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %372

361:                                              ; preds = %350
  %362 = load ptr, ptr %6, align 8, !tbaa !6
  %363 = load i32, ptr %7, align 4, !tbaa !10
  call void @begin(ptr noundef %362, i32 noundef %363)
  %364 = load ptr, ptr %6, align 8, !tbaa !6
  %365 = load i32, ptr %17, align 4, !tbaa !10
  %366 = load i32, ptr %18, align 4, !tbaa !10
  call void @finish(ptr noundef %364, i32 noundef %365, i32 noundef %366)
  %367 = load i32, ptr %12, align 4, !tbaa !10
  %368 = icmp ne i32 %367, 2
  br i1 %368, label %369, label %371

369:                                              ; preds = %361
  %370 = load ptr, ptr %6, align 8, !tbaa !6
  call void @pop(ptr noundef %370)
  br label %371

371:                                              ; preds = %369, %361
  store i32 1, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %372

372:                                              ; preds = %371, %360
  call void @llvm.lifetime.end.p0(i64 4, ptr %23) #4
  br label %791

373:                                              ; preds = %327, %324
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

374:                                              ; preds = %55
  %375 = load i32, ptr %10, align 4, !tbaa !10
  %376 = icmp eq i32 %375, 216
  br i1 %376, label %377, label %400

377:                                              ; preds = %374
  %378 = load i32, ptr %12, align 4, !tbaa !10
  %379 = icmp ne i32 %378, 2
  br i1 %379, label %380, label %400

380:                                              ; preds = %377
  %381 = load i32, ptr %12, align 4, !tbaa !10
  %382 = icmp ne i32 %381, 3
  br i1 %382, label %383, label %400

383:                                              ; preds = %380
  %384 = load i32, ptr %14, align 4, !tbaa !10
  %385 = icmp ne i32 %384, 0
  br i1 %385, label %386, label %392

386:                                              ; preds = %383
  %387 = load ptr, ptr %6, align 8, !tbaa !6
  %388 = load i32, ptr %13, align 4, !tbaa !10
  %389 = load i32, ptr %14, align 4, !tbaa !10
  %390 = call i32 @get(ptr noundef %387, i32 noundef %388, i32 noundef %389, ptr noundef %16)
  %391 = icmp ne i32 %390, 0
  br i1 %391, label %393, label %392

392:                                              ; preds = %386, %383
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

393:                                              ; preds = %386
  %394 = load ptr, ptr %6, align 8, !tbaa !6
  %395 = load i32, ptr %7, align 4, !tbaa !10
  %396 = load i32, ptr %12, align 4, !tbaa !10
  %397 = load double, ptr %16, align 8, !tbaa !20
  %398 = load i32, ptr %14, align 4, !tbaa !10
  %399 = call i32 @arithmetic(ptr noundef %394, i32 noundef %395, i32 noundef %396, i32 noundef 0, double noundef %397, i32 noundef %398, i32 noundef 0)
  store i32 %399, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

400:                                              ; preds = %380, %377, %374
  %401 = load i32, ptr %10, align 4, !tbaa !10
  %402 = icmp eq i32 %401, 220
  br i1 %402, label %406, label %403

403:                                              ; preds = %400
  %404 = load i32, ptr %10, align 4, !tbaa !10
  %405 = icmp eq i32 %404, 222
  br i1 %405, label %406, label %458

406:                                              ; preds = %403, %400
  %407 = load i32, ptr %12, align 4, !tbaa !10
  %408 = icmp ne i32 %407, 2
  br i1 %408, label %409, label %458

409:                                              ; preds = %406
  %410 = load i32, ptr %12, align 4, !tbaa !10
  %411 = icmp ne i32 %410, 3
  br i1 %411, label %412, label %458

412:                                              ; preds = %409
  call void @llvm.lifetime.start.p0(i64 4, ptr %24) #4
  %413 = load i32, ptr %12, align 4, !tbaa !10
  %414 = icmp eq i32 %413, 4
  br i1 %414, label %415, label %416

415:                                              ; preds = %412
  br label %436

416:                                              ; preds = %412
  %417 = load i32, ptr %12, align 4, !tbaa !10
  %418 = icmp eq i32 %417, 5
  br i1 %418, label %419, label %420

419:                                              ; preds = %416
  br label %434

420:                                              ; preds = %416
  %421 = load i32, ptr %12, align 4, !tbaa !10
  %422 = icmp eq i32 %421, 6
  br i1 %422, label %423, label %424

423:                                              ; preds = %420
  br label %432

424:                                              ; preds = %420
  %425 = load i32, ptr %12, align 4, !tbaa !10
  %426 = icmp eq i32 %425, 7
  br i1 %426, label %427, label %428

427:                                              ; preds = %424
  br label %430

428:                                              ; preds = %424
  %429 = load i32, ptr %12, align 4, !tbaa !10
  br label %430

430:                                              ; preds = %428, %427
  %431 = phi i32 [ 6, %427 ], [ %429, %428 ]
  br label %432

432:                                              ; preds = %430, %423
  %433 = phi i32 [ 7, %423 ], [ %431, %430 ]
  br label %434

434:                                              ; preds = %432, %419
  %435 = phi i32 [ 4, %419 ], [ %433, %432 ]
  br label %436

436:                                              ; preds = %434, %415
  %437 = phi i32 [ 5, %415 ], [ %435, %434 ]
  store i32 %437, ptr %24, align 4, !tbaa !10
  %438 = load i32, ptr %14, align 4, !tbaa !10
  %439 = icmp ne i32 %438, 0
  br i1 %439, label %440, label %445

440:                                              ; preds = %436
  %441 = load ptr, ptr %6, align 8, !tbaa !6
  %442 = load i32, ptr %14, align 4, !tbaa !10
  %443 = call i32 @get(ptr noundef %441, i32 noundef 0, i32 noundef %442, ptr noundef %16)
  %444 = icmp ne i32 %443, 0
  br i1 %444, label %446, label %445

445:                                              ; preds = %440, %436
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %457

446:                                              ; preds = %440
  %447 = load ptr, ptr %6, align 8, !tbaa !6
  %448 = load i32, ptr %7, align 4, !tbaa !10
  %449 = load i32, ptr %24, align 4, !tbaa !10
  %450 = load i32, ptr %13, align 4, !tbaa !10
  %451 = load double, ptr %16, align 8, !tbaa !20
  %452 = load i32, ptr %14, align 4, !tbaa !10
  %453 = load i32, ptr %10, align 4, !tbaa !10
  %454 = icmp eq i32 %453, 222
  %455 = zext i1 %454 to i32
  %456 = call i32 @arithmetic(ptr noundef %447, i32 noundef %448, i32 noundef %449, i32 noundef %450, double noundef %451, i32 noundef %452, i32 noundef %455)
  store i32 %456, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %457

457:                                              ; preds = %446, %445
  call void @llvm.lifetime.end.p0(i64 4, ptr %24) #4
  br label %791

458:                                              ; preds = %409, %406, %403
  %459 = load i32, ptr %10, align 4, !tbaa !10
  %460 = icmp eq i32 %459, 216
  br i1 %460, label %461, label %467

461:                                              ; preds = %458
  %462 = load i32, ptr %12, align 4, !tbaa !10
  %463 = icmp eq i32 %462, 2
  br i1 %463, label %476, label %464

464:                                              ; preds = %461
  %465 = load i32, ptr %12, align 4, !tbaa !10
  %466 = icmp eq i32 %465, 3
  br i1 %466, label %476, label %467

467:                                              ; preds = %464, %458
  %468 = load i32, ptr %10, align 4, !tbaa !10
  %469 = icmp eq i32 %468, 221
  br i1 %469, label %470, label %500

470:                                              ; preds = %467
  %471 = load i32, ptr %12, align 4, !tbaa !10
  %472 = icmp eq i32 %471, 4
  br i1 %472, label %476, label %473

473:                                              ; preds = %470
  %474 = load i32, ptr %12, align 4, !tbaa !10
  %475 = icmp eq i32 %474, 5
  br i1 %475, label %476, label %500

476:                                              ; preds = %473, %470, %464, %461
  %477 = load ptr, ptr %6, align 8, !tbaa !6
  %478 = call i32 @get(ptr noundef %477, i32 noundef 0, i32 noundef 53, ptr noundef %15)
  %479 = icmp ne i32 %478, 0
  br i1 %479, label %480, label %485

480:                                              ; preds = %476
  %481 = load ptr, ptr %6, align 8, !tbaa !6
  %482 = load i32, ptr %13, align 4, !tbaa !10
  %483 = call i32 @get(ptr noundef %481, i32 noundef %482, i32 noundef 53, ptr noundef %16)
  %484 = icmp ne i32 %483, 0
  br i1 %484, label %486, label %485

485:                                              ; preds = %480, %476
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

486:                                              ; preds = %480
  %487 = load ptr, ptr %6, align 8, !tbaa !6
  %488 = load i32, ptr %7, align 4, !tbaa !10
  call void @begin(ptr noundef %487, i32 noundef %488)
  %489 = load ptr, ptr %6, align 8, !tbaa !6
  %490 = load double, ptr %15, align 8, !tbaa !20
  %491 = load double, ptr %16, align 8, !tbaa !20
  call void @compare(ptr noundef %489, double noundef %490, double noundef %491)
  %492 = load i32, ptr %12, align 4, !tbaa !10
  %493 = icmp eq i32 %492, 3
  br i1 %493, label %497, label %494

494:                                              ; preds = %486
  %495 = load i32, ptr %12, align 4, !tbaa !10
  %496 = icmp eq i32 %495, 5
  br i1 %496, label %497, label %499

497:                                              ; preds = %494, %486
  %498 = load ptr, ptr %6, align 8, !tbaa !6
  call void @pop(ptr noundef %498)
  br label %499

499:                                              ; preds = %497, %494
  store i32 1, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

500:                                              ; preds = %473, %467
  %501 = load i32, ptr %7, align 4, !tbaa !10
  %502 = icmp eq i32 %501, 57049
  br i1 %502, label %506, label %503

503:                                              ; preds = %500
  %504 = load i32, ptr %7, align 4, !tbaa !10
  %505 = icmp eq i32 %504, 56041
  br i1 %505, label %506, label %523

506:                                              ; preds = %503, %500
  %507 = load ptr, ptr %6, align 8, !tbaa !6
  %508 = call i32 @get(ptr noundef %507, i32 noundef 0, i32 noundef 53, ptr noundef %15)
  %509 = icmp ne i32 %508, 0
  br i1 %509, label %510, label %514

510:                                              ; preds = %506
  %511 = load ptr, ptr %6, align 8, !tbaa !6
  %512 = call i32 @get(ptr noundef %511, i32 noundef 1, i32 noundef 53, ptr noundef %16)
  %513 = icmp ne i32 %512, 0
  br i1 %513, label %515, label %514

514:                                              ; preds = %510, %506
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

515:                                              ; preds = %510
  %516 = load ptr, ptr %6, align 8, !tbaa !6
  %517 = load i32, ptr %7, align 4, !tbaa !10
  call void @begin(ptr noundef %516, i32 noundef %517)
  %518 = load ptr, ptr %6, align 8, !tbaa !6
  %519 = load double, ptr %15, align 8, !tbaa !20
  %520 = load double, ptr %16, align 8, !tbaa !20
  call void @compare(ptr noundef %518, double noundef %519, double noundef %520)
  %521 = load ptr, ptr %6, align 8, !tbaa !6
  call void @pop(ptr noundef %521)
  %522 = load ptr, ptr %6, align 8, !tbaa !6
  call void @pop(ptr noundef %522)
  store i32 1, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

523:                                              ; preds = %503
  %524 = load i32, ptr %10, align 4, !tbaa !10
  %525 = icmp eq i32 %524, 217
  br i1 %525, label %526, label %554

526:                                              ; preds = %523
  %527 = load i32, ptr %12, align 4, !tbaa !10
  %528 = icmp eq i32 %527, 0
  br i1 %528, label %529, label %554

529:                                              ; preds = %526
  %530 = load ptr, ptr %6, align 8, !tbaa !6
  %531 = call i32 @room(ptr noundef %530)
  %532 = icmp ne i32 %531, 0
  br i1 %532, label %533, label %538

533:                                              ; preds = %529
  %534 = load ptr, ptr %6, align 8, !tbaa !6
  %535 = load i32, ptr %13, align 4, !tbaa !10
  %536 = call i32 @is_empty(ptr noundef %534, i32 noundef %535)
  %537 = icmp ne i32 %536, 0
  br i1 %537, label %538, label %539

538:                                              ; preds = %533, %529
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

539:                                              ; preds = %533
  call void @llvm.lifetime.start.p0(i64 16, ptr %25) #4
  %540 = load ptr, ptr %6, align 8, !tbaa !6
  %541 = getelementptr inbounds nuw %struct.Fpu, ptr %540, i32 0, i32 0
  %542 = load ptr, ptr %6, align 8, !tbaa !6
  %543 = load i32, ptr %13, align 4, !tbaa !10
  %544 = call i32 @slot(ptr noundef %542, i32 noundef %543)
  %545 = zext i32 %544 to i64
  %546 = getelementptr inbounds nuw [8 x %struct.Register], ptr %541, i64 0, i64 %545
  call void @llvm.memcpy.p0.p0.i64(ptr align 8 %25, ptr align 8 %546, i64 16, i1 false), !tbaa.struct !24
  %547 = load ptr, ptr %6, align 8, !tbaa !6
  %548 = load i32, ptr %7, align 4, !tbaa !10
  call void @begin(ptr noundef %547, i32 noundef %548)
  %549 = load ptr, ptr %6, align 8, !tbaa !6
  %550 = getelementptr inbounds nuw %struct.Register, ptr %25, i32 0, i32 0
  %551 = load i64, ptr %550, align 8, !tbaa !27
  %552 = getelementptr inbounds nuw %struct.Register, ptr %25, i32 0, i32 1
  %553 = load i16, ptr %552, align 8, !tbaa !29
  call void @push_register(ptr noundef %549, i64 noundef %551, i16 noundef zeroext %553)
  store i32 1, ptr %5, align 4
  store i32 1, ptr %19, align 4
  call void @llvm.lifetime.end.p0(i64 16, ptr %25) #4
  br label %791

554:                                              ; preds = %526, %523
  %555 = load i32, ptr %10, align 4, !tbaa !10
  %556 = icmp eq i32 %555, 217
  br i1 %556, label %557, label %631

557:                                              ; preds = %554
  %558 = load i32, ptr %12, align 4, !tbaa !10
  %559 = icmp eq i32 %558, 1
  br i1 %559, label %560, label %631

560:                                              ; preds = %557
  %561 = load ptr, ptr %6, align 8, !tbaa !6
  %562 = call i32 @is_empty(ptr noundef %561, i32 noundef 0)
  %563 = icmp ne i32 %562, 0
  br i1 %563, label %569, label %564

564:                                              ; preds = %560
  %565 = load ptr, ptr %6, align 8, !tbaa !6
  %566 = load i32, ptr %13, align 4, !tbaa !10
  %567 = call i32 @is_empty(ptr noundef %565, i32 noundef %566)
  %568 = icmp ne i32 %567, 0
  br i1 %568, label %569, label %570

569:                                              ; preds = %564, %560
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

570:                                              ; preds = %564
  call void @llvm.lifetime.start.p0(i64 4, ptr %26) #4
  %571 = load ptr, ptr %6, align 8, !tbaa !6
  %572 = call i32 @slot(ptr noundef %571, i32 noundef 0)
  store i32 %572, ptr %26, align 4, !tbaa !10
  call void @llvm.lifetime.start.p0(i64 4, ptr %27) #4
  %573 = load ptr, ptr %6, align 8, !tbaa !6
  %574 = load i32, ptr %13, align 4, !tbaa !10
  %575 = call i32 @slot(ptr noundef %573, i32 noundef %574)
  store i32 %575, ptr %27, align 4, !tbaa !10
  call void @llvm.lifetime.start.p0(i64 16, ptr %28) #4
  %576 = load ptr, ptr %6, align 8, !tbaa !6
  %577 = getelementptr inbounds nuw %struct.Fpu, ptr %576, i32 0, i32 0
  %578 = load i32, ptr %26, align 4, !tbaa !10
  %579 = zext i32 %578 to i64
  %580 = getelementptr inbounds nuw [8 x %struct.Register], ptr %577, i64 0, i64 %579
  call void @llvm.memcpy.p0.p0.i64(ptr align 8 %28, ptr align 8 %580, i64 16, i1 false), !tbaa.struct !24
  %581 = load ptr, ptr %6, align 8, !tbaa !6
  %582 = load i32, ptr %7, align 4, !tbaa !10
  call void @begin(ptr noundef %581, i32 noundef %582)
  %583 = load ptr, ptr %6, align 8, !tbaa !6
  %584 = getelementptr inbounds nuw %struct.Fpu, ptr %583, i32 0, i32 0
  %585 = load i32, ptr %27, align 4, !tbaa !10
  %586 = zext i32 %585 to i64
  %587 = getelementptr inbounds nuw [8 x %struct.Register], ptr %584, i64 0, i64 %586
  %588 = getelementptr inbounds nuw %struct.Register, ptr %587, i32 0, i32 0
  %589 = load i64, ptr %588, align 8, !tbaa !27
  %590 = load ptr, ptr %6, align 8, !tbaa !6
  %591 = getelementptr inbounds nuw %struct.Fpu, ptr %590, i32 0, i32 0
  %592 = load i32, ptr %26, align 4, !tbaa !10
  %593 = zext i32 %592 to i64
  %594 = getelementptr inbounds nuw [8 x %struct.Register], ptr %591, i64 0, i64 %593
  %595 = getelementptr inbounds nuw %struct.Register, ptr %594, i32 0, i32 0
  store i64 %589, ptr %595, align 8, !tbaa !27
  %596 = load ptr, ptr %6, align 8, !tbaa !6
  %597 = getelementptr inbounds nuw %struct.Fpu, ptr %596, i32 0, i32 0
  %598 = load i32, ptr %27, align 4, !tbaa !10
  %599 = zext i32 %598 to i64
  %600 = getelementptr inbounds nuw [8 x %struct.Register], ptr %597, i64 0, i64 %599
  %601 = getelementptr inbounds nuw %struct.Register, ptr %600, i32 0, i32 1
  %602 = load i16, ptr %601, align 8, !tbaa !29
  %603 = load ptr, ptr %6, align 8, !tbaa !6
  %604 = getelementptr inbounds nuw %struct.Fpu, ptr %603, i32 0, i32 0
  %605 = load i32, ptr %26, align 4, !tbaa !10
  %606 = zext i32 %605 to i64
  %607 = getelementptr inbounds nuw [8 x %struct.Register], ptr %604, i64 0, i64 %606
  %608 = getelementptr inbounds nuw %struct.Register, ptr %607, i32 0, i32 1
  store i16 %602, ptr %608, align 8, !tbaa !29
  %609 = getelementptr inbounds nuw %struct.Register, ptr %28, i32 0, i32 0
  %610 = load i64, ptr %609, align 8, !tbaa !27
  %611 = load ptr, ptr %6, align 8, !tbaa !6
  %612 = getelementptr inbounds nuw %struct.Fpu, ptr %611, i32 0, i32 0
  %613 = load i32, ptr %27, align 4, !tbaa !10
  %614 = zext i32 %613 to i64
  %615 = getelementptr inbounds nuw [8 x %struct.Register], ptr %612, i64 0, i64 %614
  %616 = getelementptr inbounds nuw %struct.Register, ptr %615, i32 0, i32 0
  store i64 %610, ptr %616, align 8, !tbaa !27
  %617 = getelementptr inbounds nuw %struct.Register, ptr %28, i32 0, i32 1
  %618 = load i16, ptr %617, align 8, !tbaa !29
  %619 = load ptr, ptr %6, align 8, !tbaa !6
  %620 = getelementptr inbounds nuw %struct.Fpu, ptr %619, i32 0, i32 0
  %621 = load i32, ptr %27, align 4, !tbaa !10
  %622 = zext i32 %621 to i64
  %623 = getelementptr inbounds nuw [8 x %struct.Register], ptr %620, i64 0, i64 %622
  %624 = getelementptr inbounds nuw %struct.Register, ptr %623, i32 0, i32 1
  store i16 %618, ptr %624, align 8, !tbaa !29
  %625 = load ptr, ptr %6, align 8, !tbaa !6
  %626 = getelementptr inbounds nuw %struct.Fpu, ptr %625, i32 0, i32 2
  %627 = load i16, ptr %626, align 2, !tbaa !19
  %628 = zext i16 %627 to i32
  %629 = and i32 %628, -513
  %630 = trunc i32 %629 to i16
  store i16 %630, ptr %626, align 2, !tbaa !19
  store i32 1, ptr %5, align 4
  store i32 1, ptr %19, align 4
  call void @llvm.lifetime.end.p0(i64 16, ptr %28) #4
  call void @llvm.lifetime.end.p0(i64 4, ptr %27) #4
  call void @llvm.lifetime.end.p0(i64 4, ptr %26) #4
  br label %791

631:                                              ; preds = %557, %554
  %632 = load i32, ptr %10, align 4, !tbaa !10
  %633 = icmp eq i32 %632, 221
  br i1 %633, label %634, label %687

634:                                              ; preds = %631
  %635 = load i32, ptr %12, align 4, !tbaa !10
  %636 = icmp eq i32 %635, 2
  br i1 %636, label %640, label %637

637:                                              ; preds = %634
  %638 = load i32, ptr %12, align 4, !tbaa !10
  %639 = icmp eq i32 %638, 3
  br i1 %639, label %640, label %687

640:                                              ; preds = %637, %634
  %641 = load ptr, ptr %6, align 8, !tbaa !6
  %642 = call i32 @is_empty(ptr noundef %641, i32 noundef 0)
  %643 = icmp ne i32 %642, 0
  br i1 %643, label %644, label %645

644:                                              ; preds = %640
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

645:                                              ; preds = %640
  call void @llvm.lifetime.start.p0(i64 16, ptr %29) #4
  %646 = load ptr, ptr %6, align 8, !tbaa !6
  %647 = getelementptr inbounds nuw %struct.Fpu, ptr %646, i32 0, i32 0
  %648 = load ptr, ptr %6, align 8, !tbaa !6
  %649 = call i32 @slot(ptr noundef %648, i32 noundef 0)
  %650 = zext i32 %649 to i64
  %651 = getelementptr inbounds nuw [8 x %struct.Register], ptr %647, i64 0, i64 %650
  call void @llvm.memcpy.p0.p0.i64(ptr align 8 %29, ptr align 8 %651, i64 16, i1 false), !tbaa.struct !24
  call void @llvm.lifetime.start.p0(i64 4, ptr %30) #4
  %652 = load ptr, ptr %6, align 8, !tbaa !6
  %653 = load i32, ptr %13, align 4, !tbaa !10
  %654 = call i32 @slot(ptr noundef %652, i32 noundef %653)
  store i32 %654, ptr %30, align 4, !tbaa !10
  %655 = load ptr, ptr %6, align 8, !tbaa !6
  %656 = load i32, ptr %7, align 4, !tbaa !10
  call void @begin(ptr noundef %655, i32 noundef %656)
  %657 = getelementptr inbounds nuw %struct.Register, ptr %29, i32 0, i32 0
  %658 = load i64, ptr %657, align 8, !tbaa !27
  %659 = load ptr, ptr %6, align 8, !tbaa !6
  %660 = getelementptr inbounds nuw %struct.Fpu, ptr %659, i32 0, i32 0
  %661 = load i32, ptr %30, align 4, !tbaa !10
  %662 = zext i32 %661 to i64
  %663 = getelementptr inbounds nuw [8 x %struct.Register], ptr %660, i64 0, i64 %662
  %664 = getelementptr inbounds nuw %struct.Register, ptr %663, i32 0, i32 0
  store i64 %658, ptr %664, align 8, !tbaa !27
  %665 = getelementptr inbounds nuw %struct.Register, ptr %29, i32 0, i32 1
  %666 = load i16, ptr %665, align 8, !tbaa !29
  %667 = load ptr, ptr %6, align 8, !tbaa !6
  %668 = getelementptr inbounds nuw %struct.Fpu, ptr %667, i32 0, i32 0
  %669 = load i32, ptr %30, align 4, !tbaa !10
  %670 = zext i32 %669 to i64
  %671 = getelementptr inbounds nuw [8 x %struct.Register], ptr %668, i64 0, i64 %670
  %672 = getelementptr inbounds nuw %struct.Register, ptr %671, i32 0, i32 1
  store i16 %666, ptr %672, align 8, !tbaa !29
  %673 = load i32, ptr %30, align 4, !tbaa !10
  %674 = shl i32 1, %673
  %675 = xor i32 %674, -1
  %676 = load ptr, ptr %6, align 8, !tbaa !6
  %677 = getelementptr inbounds nuw %struct.Fpu, ptr %676, i32 0, i32 3
  %678 = load i8, ptr %677, align 4, !tbaa !30
  %679 = zext i8 %678 to i32
  %680 = and i32 %679, %675
  %681 = trunc i32 %680 to i8
  store i8 %681, ptr %677, align 4, !tbaa !30
  %682 = load i32, ptr %12, align 4, !tbaa !10
  %683 = icmp eq i32 %682, 3
  br i1 %683, label %684, label %686

684:                                              ; preds = %645
  %685 = load ptr, ptr %6, align 8, !tbaa !6
  call void @pop(ptr noundef %685)
  br label %686

686:                                              ; preds = %684, %645
  store i32 1, ptr %5, align 4
  store i32 1, ptr %19, align 4
  call void @llvm.lifetime.end.p0(i64 4, ptr %30) #4
  call void @llvm.lifetime.end.p0(i64 16, ptr %29) #4
  br label %791

687:                                              ; preds = %637, %631
  %688 = load i32, ptr %7, align 4, !tbaa !10
  %689 = icmp eq i32 %688, 55776
  br i1 %689, label %693, label %690

690:                                              ; preds = %687
  %691 = load i32, ptr %7, align 4, !tbaa !10
  %692 = icmp eq i32 %691, 55777
  br i1 %692, label %693, label %740

693:                                              ; preds = %690, %687
  %694 = load ptr, ptr %6, align 8, !tbaa !6
  %695 = call i32 @is_empty(ptr noundef %694, i32 noundef 0)
  %696 = icmp ne i32 %695, 0
  br i1 %696, label %697, label %698

697:                                              ; preds = %693
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

698:                                              ; preds = %693
  call void @llvm.lifetime.start.p0(i64 4, ptr %31) #4
  %699 = load ptr, ptr %6, align 8, !tbaa !6
  %700 = call i32 @slot(ptr noundef %699, i32 noundef 0)
  store i32 %700, ptr %31, align 4, !tbaa !10
  %701 = load ptr, ptr %6, align 8, !tbaa !6
  %702 = load i32, ptr %7, align 4, !tbaa !10
  call void @begin(ptr noundef %701, i32 noundef %702)
  %703 = load i32, ptr %7, align 4, !tbaa !10
  %704 = icmp eq i32 %703, 55776
  br i1 %704, label %705, label %715

705:                                              ; preds = %698
  %706 = load ptr, ptr %6, align 8, !tbaa !6
  %707 = getelementptr inbounds nuw %struct.Fpu, ptr %706, i32 0, i32 0
  %708 = load i32, ptr %31, align 4, !tbaa !10
  %709 = zext i32 %708 to i64
  %710 = getelementptr inbounds nuw [8 x %struct.Register], ptr %707, i64 0, i64 %709
  %711 = getelementptr inbounds nuw %struct.Register, ptr %710, i32 0, i32 1
  %712 = load i16, ptr %711, align 8, !tbaa !29
  %713 = zext i16 %712 to i32
  %714 = xor i32 %713, 32768
  br label %725

715:                                              ; preds = %698
  %716 = load ptr, ptr %6, align 8, !tbaa !6
  %717 = getelementptr inbounds nuw %struct.Fpu, ptr %716, i32 0, i32 0
  %718 = load i32, ptr %31, align 4, !tbaa !10
  %719 = zext i32 %718 to i64
  %720 = getelementptr inbounds nuw [8 x %struct.Register], ptr %717, i64 0, i64 %719
  %721 = getelementptr inbounds nuw %struct.Register, ptr %720, i32 0, i32 1
  %722 = load i16, ptr %721, align 8, !tbaa !29
  %723 = zext i16 %722 to i32
  %724 = and i32 %723, 32767
  br label %725

725:                                              ; preds = %715, %705
  %726 = phi i32 [ %714, %705 ], [ %724, %715 ]
  %727 = trunc i32 %726 to i16
  %728 = load ptr, ptr %6, align 8, !tbaa !6
  %729 = getelementptr inbounds nuw %struct.Fpu, ptr %728, i32 0, i32 0
  %730 = load i32, ptr %31, align 4, !tbaa !10
  %731 = zext i32 %730 to i64
  %732 = getelementptr inbounds nuw [8 x %struct.Register], ptr %729, i64 0, i64 %731
  %733 = getelementptr inbounds nuw %struct.Register, ptr %732, i32 0, i32 1
  store i16 %727, ptr %733, align 8, !tbaa !29
  %734 = load ptr, ptr %6, align 8, !tbaa !6
  %735 = getelementptr inbounds nuw %struct.Fpu, ptr %734, i32 0, i32 2
  %736 = load i16, ptr %735, align 2, !tbaa !19
  %737 = zext i16 %736 to i32
  %738 = and i32 %737, -513
  %739 = trunc i32 %738 to i16
  store i16 %739, ptr %735, align 2, !tbaa !19
  store i32 1, ptr %5, align 4
  store i32 1, ptr %19, align 4
  call void @llvm.lifetime.end.p0(i64 4, ptr %31) #4
  br label %791

740:                                              ; preds = %690
  %741 = load i32, ptr %7, align 4, !tbaa !10
  %742 = icmp eq i32 %741, 55784
  br i1 %742, label %746, label %743

743:                                              ; preds = %740
  %744 = load i32, ptr %7, align 4, !tbaa !10
  %745 = icmp eq i32 %744, 55790
  br i1 %745, label %746, label %759

746:                                              ; preds = %743, %740
  %747 = load ptr, ptr %6, align 8, !tbaa !6
  %748 = call i32 @room(ptr noundef %747)
  %749 = icmp ne i32 %748, 0
  br i1 %749, label %751, label %750

750:                                              ; preds = %746
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

751:                                              ; preds = %746
  %752 = load ptr, ptr %6, align 8, !tbaa !6
  %753 = load i32, ptr %7, align 4, !tbaa !10
  call void @begin(ptr noundef %752, i32 noundef %753)
  %754 = load ptr, ptr %6, align 8, !tbaa !6
  %755 = load i32, ptr %7, align 4, !tbaa !10
  %756 = icmp eq i32 %755, 55784
  %757 = zext i1 %756 to i64
  %758 = select i1 %756, double 1.000000e+00, double 0.000000e+00
  call void @push(ptr noundef %754, double noundef %758)
  store i32 1, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

759:                                              ; preds = %743
  %760 = load i32, ptr %7, align 4, !tbaa !10
  %761 = icmp eq i32 %760, 55802
  br i1 %761, label %762, label %790

762:                                              ; preds = %759
  %763 = load i32, ptr %14, align 4, !tbaa !10
  %764 = icmp ne i32 %763, 0
  br i1 %764, label %765, label %770

765:                                              ; preds = %762
  %766 = load ptr, ptr %6, align 8, !tbaa !6
  %767 = load i32, ptr %14, align 4, !tbaa !10
  %768 = call i32 @get(ptr noundef %766, i32 noundef 0, i32 noundef %767, ptr noundef %15)
  %769 = icmp ne i32 %768, 0
  br i1 %769, label %771, label %770

770:                                              ; preds = %765, %762
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

771:                                              ; preds = %765
  call void @llvm.lifetime.start.p0(i64 8, ptr %32) #4
  %772 = load ptr, ptr %6, align 8, !tbaa !6
  %773 = load double, ptr %15, align 8, !tbaa !20
  %774 = load double, ptr %15, align 8, !tbaa !20
  %775 = load i32, ptr %14, align 4, !tbaa !10
  %776 = call i32 @operate(ptr noundef %772, i32 noundef 8, double noundef %773, double noundef %774, i32 noundef %775, ptr noundef %32, ptr noundef %17, ptr noundef %18)
  %777 = icmp ne i32 %776, 0
  br i1 %777, label %779, label %778

778:                                              ; preds = %771
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %789

779:                                              ; preds = %771
  %780 = load ptr, ptr %6, align 8, !tbaa !6
  %781 = load i32, ptr %7, align 4, !tbaa !10
  call void @begin(ptr noundef %780, i32 noundef %781)
  %782 = load ptr, ptr %6, align 8, !tbaa !6
  %783 = load i32, ptr %17, align 4, !tbaa !10
  %784 = load i32, ptr %18, align 4, !tbaa !10
  call void @finish(ptr noundef %782, i32 noundef %783, i32 noundef %784)
  %785 = load ptr, ptr %6, align 8, !tbaa !6
  %786 = load ptr, ptr %6, align 8, !tbaa !6
  %787 = call i32 @slot(ptr noundef %786, i32 noundef 0)
  %788 = load double, ptr %32, align 8, !tbaa !20
  call void @set(ptr noundef %785, i32 noundef %787, double noundef %788)
  store i32 1, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %789

789:                                              ; preds = %779, %778
  call void @llvm.lifetime.end.p0(i64 8, ptr %32) #4
  br label %791

790:                                              ; preds = %759
  store i32 0, ptr %5, align 4
  store i32 1, ptr %19, align 4
  br label %791

791:                                              ; preds = %790, %789, %770, %751, %750, %725, %697, %686, %644, %570, %569, %539, %538, %515, %514, %499, %485, %457, %393, %392, %373, %372, %308, %292, %278, %246, %232, %176, %175, %140, %139, %128, %117, %91, %82, %73, %47
  call void @llvm.lifetime.end.p0(i64 4, ptr %18) #4
  call void @llvm.lifetime.end.p0(i64 4, ptr %17) #4
  call void @llvm.lifetime.end.p0(i64 8, ptr %16) #4
  call void @llvm.lifetime.end.p0(i64 8, ptr %15) #4
  call void @llvm.lifetime.end.p0(i64 4, ptr %14) #4
  call void @llvm.lifetime.end.p0(i64 4, ptr %13) #4
  call void @llvm.lifetime.end.p0(i64 4, ptr %12) #4
  call void @llvm.lifetime.end.p0(i64 4, ptr %11) #4
  call void @llvm.lifetime.end.p0(i64 4, ptr %10) #4
  %792 = load i32, ptr %5, align 4
  ret i32 %792
}

; Function Attrs: nocallback nofree nosync nounwind willreturn memory(argmem: readwrite)
declare void @llvm.lifetime.start.p0(i64 immarg, ptr captures(none)) #1

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal i32 @precision(ptr noundef %0) #0 {
  %2 = alloca ptr, align 8
  %3 = alloca i32, align 4
  store ptr %0, ptr %2, align 8, !tbaa !6
  call void @llvm.lifetime.start.p0(i64 4, ptr %3) #4
  %4 = load ptr, ptr %2, align 8, !tbaa !6
  %5 = getelementptr inbounds nuw %struct.Fpu, ptr %4, i32 0, i32 1
  %6 = load i16, ptr %5, align 8, !tbaa !31
  %7 = zext i16 %6 to i32
  %8 = ashr i32 %7, 8
  %9 = and i32 %8, 3
  store i32 %9, ptr %3, align 4, !tbaa !10
  %10 = load i32, ptr %3, align 4, !tbaa !10
  %11 = icmp eq i32 %10, 0
  br i1 %11, label %12, label %13

12:                                               ; preds = %1
  br label %18

13:                                               ; preds = %1
  %14 = load i32, ptr %3, align 4, !tbaa !10
  %15 = icmp eq i32 %14, 2
  %16 = zext i1 %15 to i64
  %17 = select i1 %15, i32 53, i32 0
  br label %18

18:                                               ; preds = %13, %12
  %19 = phi i32 [ 24, %12 ], [ %17, %13 ]
  call void @llvm.lifetime.end.p0(i64 4, ptr %3) #4
  ret i32 %19
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal i32 @normal32(i32 noundef %0, ptr noundef %1) #0 {
  %3 = alloca i32, align 4
  %4 = alloca i32, align 4
  %5 = alloca ptr, align 8
  %6 = alloca i32, align 4
  %7 = alloca i32, align 4
  %8 = alloca float, align 4
  store i32 %0, ptr %4, align 4, !tbaa !10
  store ptr %1, ptr %5, align 8, !tbaa !32
  call void @llvm.lifetime.start.p0(i64 4, ptr %6) #4
  %9 = load i32, ptr %4, align 4, !tbaa !10
  %10 = lshr i32 %9, 23
  %11 = and i32 %10, 255
  store i32 %11, ptr %6, align 4, !tbaa !10
  %12 = load i32, ptr %6, align 4, !tbaa !10
  %13 = icmp eq i32 %12, 255
  br i1 %13, label %21, label %14

14:                                               ; preds = %2
  %15 = load i32, ptr %6, align 4, !tbaa !10
  %16 = icmp eq i32 %15, 0
  br i1 %16, label %17, label %22

17:                                               ; preds = %14
  %18 = load i32, ptr %4, align 4, !tbaa !10
  %19 = shl i32 %18, 1
  %20 = icmp ne i32 %19, 0
  br i1 %20, label %21, label %22

21:                                               ; preds = %17, %2
  store i32 0, ptr %3, align 4
  store i32 1, ptr %7, align 4
  br label %26

22:                                               ; preds = %17, %14
  call void @llvm.lifetime.start.p0(i64 4, ptr %8) #4
  call void @llvm.memcpy.p0.p0.i64(ptr align 4 %8, ptr align 4 %4, i64 4, i1 false)
  %23 = load float, ptr %8, align 4, !tbaa !22
  %24 = fpext float %23 to double
  %25 = load ptr, ptr %5, align 8, !tbaa !32
  store double %24, ptr %25, align 8, !tbaa !20
  store i32 1, ptr %3, align 4
  store i32 1, ptr %7, align 4
  call void @llvm.lifetime.end.p0(i64 4, ptr %8) #4
  br label %26

26:                                               ; preds = %22, %21
  call void @llvm.lifetime.end.p0(i64 4, ptr %6) #4
  %27 = load i32, ptr %3, align 4
  ret i32 %27
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal i32 @normal64(i64 noundef %0, ptr noundef %1) #0 {
  %3 = alloca i32, align 4
  %4 = alloca i64, align 8
  %5 = alloca ptr, align 8
  %6 = alloca i32, align 4
  %7 = alloca i32, align 4
  store i64 %0, ptr %4, align 8, !tbaa !12
  store ptr %1, ptr %5, align 8, !tbaa !32
  call void @llvm.lifetime.start.p0(i64 4, ptr %6) #4
  %8 = load i64, ptr %4, align 8, !tbaa !12
  %9 = lshr i64 %8, 52
  %10 = and i64 %9, 2047
  %11 = trunc i64 %10 to i32
  store i32 %11, ptr %6, align 4, !tbaa !10
  %12 = load i64, ptr %4, align 8, !tbaa !12
  %13 = shl i64 %12, 1
  %14 = icmp ne i64 %13, 0
  br i1 %14, label %15, label %22

15:                                               ; preds = %2
  %16 = load i32, ptr %6, align 4, !tbaa !10
  %17 = icmp slt i32 %16, 573
  br i1 %17, label %21, label %18

18:                                               ; preds = %15
  %19 = load i32, ptr %6, align 4, !tbaa !10
  %20 = icmp sgt i32 %19, 1473
  br i1 %20, label %21, label %22

21:                                               ; preds = %18, %15
  store i32 0, ptr %3, align 4
  store i32 1, ptr %7, align 4
  br label %26

22:                                               ; preds = %18, %2
  %23 = load i64, ptr %4, align 8, !tbaa !12
  %24 = call double @from_bits(i64 noundef %23)
  %25 = load ptr, ptr %5, align 8, !tbaa !32
  store double %24, ptr %25, align 8, !tbaa !20
  store i32 1, ptr %3, align 4
  store i32 1, ptr %7, align 4
  br label %26

26:                                               ; preds = %22, %21
  call void @llvm.lifetime.end.p0(i64 4, ptr %6) #4
  %27 = load i32, ptr %3, align 4
  ret i32 %27
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal i32 @get(ptr noundef %0, i32 noundef %1, i32 noundef %2, ptr noundef %3) #0 {
  %5 = alloca i32, align 4
  %6 = alloca ptr, align 8
  %7 = alloca i32, align 4
  %8 = alloca i32, align 4
  %9 = alloca ptr, align 8
  %10 = alloca ptr, align 8
  %11 = alloca i64, align 8
  %12 = alloca i32, align 4
  %13 = alloca i32, align 4
  %14 = alloca i32, align 4
  store ptr %0, ptr %6, align 8, !tbaa !6
  store i32 %1, ptr %7, align 4, !tbaa !10
  store i32 %2, ptr %8, align 4, !tbaa !10
  store ptr %3, ptr %9, align 8, !tbaa !32
  %15 = load ptr, ptr %6, align 8, !tbaa !6
  %16 = load i32, ptr %7, align 4, !tbaa !10
  %17 = call i32 @is_empty(ptr noundef %15, i32 noundef %16)
  %18 = icmp ne i32 %17, 0
  br i1 %18, label %19, label %20

19:                                               ; preds = %4
  store i32 0, ptr %5, align 4
  br label %85

20:                                               ; preds = %4
  call void @llvm.lifetime.start.p0(i64 8, ptr %10) #4
  %21 = load ptr, ptr %6, align 8, !tbaa !6
  %22 = getelementptr inbounds nuw %struct.Fpu, ptr %21, i32 0, i32 0
  %23 = load ptr, ptr %6, align 8, !tbaa !6
  %24 = load i32, ptr %7, align 4, !tbaa !10
  %25 = call i32 @slot(ptr noundef %23, i32 noundef %24)
  %26 = zext i32 %25 to i64
  %27 = getelementptr inbounds nuw [8 x %struct.Register], ptr %22, i64 0, i64 %26
  store ptr %27, ptr %10, align 8, !tbaa !6
  call void @llvm.lifetime.start.p0(i64 8, ptr %11) #4
  %28 = load ptr, ptr %10, align 8, !tbaa !6
  %29 = getelementptr inbounds nuw %struct.Register, ptr %28, i32 0, i32 0
  %30 = load i64, ptr %29, align 8, !tbaa !27
  store i64 %30, ptr %11, align 8, !tbaa !12
  call void @llvm.lifetime.start.p0(i64 4, ptr %12) #4
  %31 = load ptr, ptr %10, align 8, !tbaa !6
  %32 = getelementptr inbounds nuw %struct.Register, ptr %31, i32 0, i32 1
  %33 = load i16, ptr %32, align 8, !tbaa !29
  %34 = zext i16 %33 to i32
  store i32 %34, ptr %12, align 4, !tbaa !10
  call void @llvm.lifetime.start.p0(i64 4, ptr %13) #4
  %35 = load i32, ptr %12, align 4, !tbaa !10
  %36 = and i32 %35, 32767
  %37 = sub nsw i32 %36, 16383
  store i32 %37, ptr %13, align 4, !tbaa !10
  %38 = load i64, ptr %11, align 8, !tbaa !12
  %39 = icmp eq i64 %38, 0
  br i1 %39, label %40, label %51

40:                                               ; preds = %20
  %41 = load i32, ptr %12, align 4, !tbaa !10
  %42 = and i32 %41, 32767
  %43 = icmp eq i32 %42, 0
  br i1 %43, label %44, label %51

44:                                               ; preds = %40
  %45 = load i32, ptr %12, align 4, !tbaa !10
  %46 = lshr i32 %45, 15
  %47 = zext i32 %46 to i64
  %48 = shl i64 %47, 63
  %49 = call double @from_bits(i64 noundef %48)
  %50 = load ptr, ptr %9, align 8, !tbaa !32
  store double %49, ptr %50, align 8, !tbaa !20
  store i32 1, ptr %5, align 4
  store i32 1, ptr %14, align 4
  br label %84

51:                                               ; preds = %40, %20
  %52 = load i64, ptr %11, align 8, !tbaa !12
  %53 = lshr i64 %52, 63
  %54 = icmp ne i64 %53, 0
  br i1 %54, label %55, label %67

55:                                               ; preds = %51
  %56 = load i64, ptr %11, align 8, !tbaa !12
  %57 = load i32, ptr %8, align 4, !tbaa !10
  %58 = zext i32 %57 to i64
  %59 = shl i64 %56, %58
  %60 = icmp ne i64 %59, 0
  br i1 %60, label %67, label %61

61:                                               ; preds = %55
  %62 = load i32, ptr %13, align 4, !tbaa !10
  %63 = icmp slt i32 %62, -450
  br i1 %63, label %67, label %64

64:                                               ; preds = %61
  %65 = load i32, ptr %13, align 4, !tbaa !10
  %66 = icmp sgt i32 %65, 450
  br i1 %66, label %67, label %68

67:                                               ; preds = %64, %61, %55, %51
  store i32 0, ptr %5, align 4
  store i32 1, ptr %14, align 4
  br label %84

68:                                               ; preds = %64
  %69 = load i32, ptr %12, align 4, !tbaa !10
  %70 = lshr i32 %69, 15
  %71 = zext i32 %70 to i64
  %72 = shl i64 %71, 63
  %73 = load i32, ptr %13, align 4, !tbaa !10
  %74 = add nsw i32 %73, 1023
  %75 = sext i32 %74 to i64
  %76 = shl i64 %75, 52
  %77 = or i64 %72, %76
  %78 = load i64, ptr %11, align 8, !tbaa !12
  %79 = shl i64 %78, 1
  %80 = lshr i64 %79, 12
  %81 = or i64 %77, %80
  %82 = call double @from_bits(i64 noundef %81)
  %83 = load ptr, ptr %9, align 8, !tbaa !32
  store double %82, ptr %83, align 8, !tbaa !20
  store i32 1, ptr %5, align 4
  store i32 1, ptr %14, align 4
  br label %84

84:                                               ; preds = %68, %67, %44
  call void @llvm.lifetime.end.p0(i64 4, ptr %13) #4
  call void @llvm.lifetime.end.p0(i64 4, ptr %12) #4
  call void @llvm.lifetime.end.p0(i64 8, ptr %11) #4
  call void @llvm.lifetime.end.p0(i64 8, ptr %10) #4
  br label %85

85:                                               ; preds = %84, %19
  %86 = load i32, ptr %5, align 4
  ret i32 %86
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal void @begin(ptr noundef %0, i32 noundef %1) #0 {
  %3 = alloca ptr, align 8
  %4 = alloca i32, align 4
  store ptr %0, ptr %3, align 8, !tbaa !6
  store i32 %1, ptr %4, align 4, !tbaa !10
  %5 = load ptr, ptr %3, align 8, !tbaa !6
  %6 = getelementptr inbounds nuw %struct.Fpu, ptr %5, i32 0, i32 6
  store i8 0, ptr %6, align 8, !tbaa !16
  %7 = load i32, ptr %4, align 4, !tbaa !10
  %8 = and i32 %7, 2047
  %9 = trunc i32 %8 to i16
  %10 = load ptr, ptr %3, align 8, !tbaa !6
  %11 = getelementptr inbounds nuw %struct.Fpu, ptr %10, i32 0, i32 5
  store i16 %9, ptr %11, align 2, !tbaa !34
  ret void
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal void @compare(ptr noundef %0, double noundef %1, double noundef %2) #0 {
  %4 = alloca ptr, align 8
  %5 = alloca double, align 8
  %6 = alloca double, align 8
  %7 = alloca i32, align 4
  store ptr %0, ptr %4, align 8, !tbaa !6
  store double %1, ptr %5, align 8, !tbaa !20
  store double %2, ptr %6, align 8, !tbaa !20
  call void @llvm.lifetime.start.p0(i64 4, ptr %7) #4
  %8 = load double, ptr %5, align 8, !tbaa !20
  %9 = load double, ptr %6, align 8, !tbaa !20
  %10 = fcmp oeq double %8, %9
  br i1 %10, label %11, label %12

11:                                               ; preds = %3
  br label %18

12:                                               ; preds = %3
  %13 = load double, ptr %5, align 8, !tbaa !20
  %14 = load double, ptr %6, align 8, !tbaa !20
  %15 = fcmp olt double %13, %14
  %16 = zext i1 %15 to i64
  %17 = select i1 %15, i32 256, i32 0
  br label %18

18:                                               ; preds = %12, %11
  %19 = phi i32 [ 16384, %11 ], [ %17, %12 ]
  store i32 %19, ptr %7, align 4, !tbaa !10
  %20 = load ptr, ptr %4, align 8, !tbaa !6
  %21 = getelementptr inbounds nuw %struct.Fpu, ptr %20, i32 0, i32 2
  %22 = load i16, ptr %21, align 2, !tbaa !19
  %23 = zext i16 %22 to i32
  %24 = and i32 %23, -18177
  %25 = load i32, ptr %7, align 4, !tbaa !10
  %26 = or i32 %24, %25
  %27 = trunc i32 %26 to i16
  %28 = load ptr, ptr %4, align 8, !tbaa !6
  %29 = getelementptr inbounds nuw %struct.Fpu, ptr %28, i32 0, i32 2
  store i16 %27, ptr %29, align 2, !tbaa !19
  call void @llvm.lifetime.end.p0(i64 4, ptr %7) #4
  ret void
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal void @pop(ptr noundef %0) #0 {
  %2 = alloca ptr, align 8
  store ptr %0, ptr %2, align 8, !tbaa !6
  %3 = load ptr, ptr %2, align 8, !tbaa !6
  %4 = call i32 @slot(ptr noundef %3, i32 noundef 0)
  %5 = shl i32 1, %4
  %6 = load ptr, ptr %2, align 8, !tbaa !6
  %7 = getelementptr inbounds nuw %struct.Fpu, ptr %6, i32 0, i32 3
  %8 = load i8, ptr %7, align 4, !tbaa !30
  %9 = zext i8 %8 to i32
  %10 = or i32 %9, %5
  %11 = trunc i32 %10 to i8
  store i8 %11, ptr %7, align 4, !tbaa !30
  %12 = load ptr, ptr %2, align 8, !tbaa !6
  %13 = load ptr, ptr %2, align 8, !tbaa !6
  %14 = call i32 @top(ptr noundef %13)
  %15 = add i32 %14, 1
  call void @set_top(ptr noundef %12, i32 noundef %15)
  ret void
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal i64 @to_bits(double noundef %0) #0 {
  %2 = alloca double, align 8
  %3 = alloca i64, align 8
  store double %0, ptr %2, align 8, !tbaa !20
  call void @llvm.lifetime.start.p0(i64 8, ptr %3) #4
  call void @llvm.memcpy.p0.p0.i64(ptr align 8 %3, ptr align 8 %2, i64 8, i1 false)
  %4 = load i64, ptr %3, align 8, !tbaa !12
  call void @llvm.lifetime.end.p0(i64 8, ptr %3) #4
  ret i64 %4
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal i32 @arithmetic(ptr noundef %0, i32 noundef %1, i32 noundef %2, i32 noundef %3, double noundef %4, i32 noundef %5, i32 noundef %6) #0 {
  %8 = alloca i32, align 4
  %9 = alloca ptr, align 8
  %10 = alloca i32, align 4
  %11 = alloca i32, align 4
  %12 = alloca i32, align 4
  %13 = alloca double, align 8
  %14 = alloca i32, align 4
  %15 = alloca i32, align 4
  %16 = alloca double, align 8
  %17 = alloca double, align 8
  %18 = alloca i32, align 4
  %19 = alloca i32, align 4
  %20 = alloca i32, align 4
  %21 = alloca i32, align 4
  store ptr %0, ptr %9, align 8, !tbaa !6
  store i32 %1, ptr %10, align 4, !tbaa !10
  store i32 %2, ptr %11, align 4, !tbaa !10
  store i32 %3, ptr %12, align 4, !tbaa !10
  store double %4, ptr %13, align 8, !tbaa !20
  store i32 %5, ptr %14, align 4, !tbaa !10
  store i32 %6, ptr %15, align 4, !tbaa !10
  call void @llvm.lifetime.start.p0(i64 8, ptr %16) #4
  call void @llvm.lifetime.start.p0(i64 8, ptr %17) #4
  call void @llvm.lifetime.start.p0(i64 4, ptr %18) #4
  call void @llvm.lifetime.start.p0(i64 4, ptr %19) #4
  %22 = load ptr, ptr %9, align 8, !tbaa !6
  %23 = load i32, ptr %12, align 4, !tbaa !10
  %24 = load i32, ptr %14, align 4, !tbaa !10
  %25 = call i32 @get(ptr noundef %22, i32 noundef %23, i32 noundef %24, ptr noundef %16)
  %26 = icmp ne i32 %25, 0
  br i1 %26, label %28, label %27

27:                                               ; preds = %7
  store i32 0, ptr %8, align 4
  store i32 1, ptr %20, align 4
  br label %76

28:                                               ; preds = %7
  call void @llvm.lifetime.start.p0(i64 4, ptr %21) #4
  %29 = load i32, ptr %11, align 4, !tbaa !10
  %30 = icmp eq i32 %29, 5
  br i1 %30, label %34, label %31

31:                                               ; preds = %28
  %32 = load i32, ptr %11, align 4, !tbaa !10
  %33 = icmp eq i32 %32, 7
  br label %34

34:                                               ; preds = %31, %28
  %35 = phi i1 [ true, %28 ], [ %33, %31 ]
  %36 = zext i1 %35 to i32
  store i32 %36, ptr %21, align 4, !tbaa !10
  %37 = load ptr, ptr %9, align 8, !tbaa !6
  %38 = load i32, ptr %11, align 4, !tbaa !10
  %39 = load i32, ptr %21, align 4, !tbaa !10
  %40 = icmp ne i32 %39, 0
  br i1 %40, label %41, label %43

41:                                               ; preds = %34
  %42 = load double, ptr %13, align 8, !tbaa !20
  br label %45

43:                                               ; preds = %34
  %44 = load double, ptr %16, align 8, !tbaa !20
  br label %45

45:                                               ; preds = %43, %41
  %46 = phi double [ %42, %41 ], [ %44, %43 ]
  %47 = load i32, ptr %21, align 4, !tbaa !10
  %48 = icmp ne i32 %47, 0
  br i1 %48, label %49, label %51

49:                                               ; preds = %45
  %50 = load double, ptr %16, align 8, !tbaa !20
  br label %53

51:                                               ; preds = %45
  %52 = load double, ptr %13, align 8, !tbaa !20
  br label %53

53:                                               ; preds = %51, %49
  %54 = phi double [ %50, %49 ], [ %52, %51 ]
  %55 = load i32, ptr %14, align 4, !tbaa !10
  %56 = call i32 @operate(ptr noundef %37, i32 noundef %38, double noundef %46, double noundef %54, i32 noundef %55, ptr noundef %17, ptr noundef %18, ptr noundef %19)
  %57 = icmp ne i32 %56, 0
  br i1 %57, label %59, label %58

58:                                               ; preds = %53
  store i32 0, ptr %8, align 4
  store i32 1, ptr %20, align 4
  br label %75

59:                                               ; preds = %53
  %60 = load ptr, ptr %9, align 8, !tbaa !6
  %61 = load i32, ptr %10, align 4, !tbaa !10
  call void @begin(ptr noundef %60, i32 noundef %61)
  %62 = load ptr, ptr %9, align 8, !tbaa !6
  %63 = load i32, ptr %18, align 4, !tbaa !10
  %64 = load i32, ptr %19, align 4, !tbaa !10
  call void @finish(ptr noundef %62, i32 noundef %63, i32 noundef %64)
  %65 = load ptr, ptr %9, align 8, !tbaa !6
  %66 = load ptr, ptr %9, align 8, !tbaa !6
  %67 = load i32, ptr %12, align 4, !tbaa !10
  %68 = call i32 @slot(ptr noundef %66, i32 noundef %67)
  %69 = load double, ptr %17, align 8, !tbaa !20
  call void @set(ptr noundef %65, i32 noundef %68, double noundef %69)
  %70 = load i32, ptr %15, align 4, !tbaa !10
  %71 = icmp ne i32 %70, 0
  br i1 %71, label %72, label %74

72:                                               ; preds = %59
  %73 = load ptr, ptr %9, align 8, !tbaa !6
  call void @pop(ptr noundef %73)
  br label %74

74:                                               ; preds = %72, %59
  store i32 1, ptr %8, align 4
  store i32 1, ptr %20, align 4
  br label %75

75:                                               ; preds = %74, %58
  call void @llvm.lifetime.end.p0(i64 4, ptr %21) #4
  br label %76

76:                                               ; preds = %75, %27
  call void @llvm.lifetime.end.p0(i64 4, ptr %19) #4
  call void @llvm.lifetime.end.p0(i64 4, ptr %18) #4
  call void @llvm.lifetime.end.p0(i64 8, ptr %17) #4
  call void @llvm.lifetime.end.p0(i64 8, ptr %16) #4
  %77 = load i32, ptr %8, align 4
  ret i32 %77
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal i32 @room(ptr noundef %0) #0 {
  %2 = alloca ptr, align 8
  store ptr %0, ptr %2, align 8, !tbaa !6
  %3 = load ptr, ptr %2, align 8, !tbaa !6
  %4 = call i32 @is_empty(ptr noundef %3, i32 noundef 7)
  ret i32 %4
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal void @push(ptr noundef %0, double noundef %1) #0 {
  %3 = alloca ptr, align 8
  %4 = alloca double, align 8
  store ptr %0, ptr %3, align 8, !tbaa !6
  store double %1, ptr %4, align 8, !tbaa !20
  %5 = load ptr, ptr %3, align 8, !tbaa !6
  %6 = load ptr, ptr %3, align 8, !tbaa !6
  %7 = call i32 @top(ptr noundef %6)
  %8 = add i32 %7, 7
  call void @set_top(ptr noundef %5, i32 noundef %8)
  %9 = load ptr, ptr %3, align 8, !tbaa !6
  %10 = getelementptr inbounds nuw %struct.Fpu, ptr %9, i32 0, i32 2
  %11 = load i16, ptr %10, align 2, !tbaa !19
  %12 = zext i16 %11 to i32
  %13 = and i32 %12, -513
  %14 = trunc i32 %13 to i16
  store i16 %14, ptr %10, align 2, !tbaa !19
  %15 = load ptr, ptr %3, align 8, !tbaa !6
  %16 = load ptr, ptr %3, align 8, !tbaa !6
  %17 = call i32 @slot(ptr noundef %16, i32 noundef 0)
  %18 = load double, ptr %4, align 8, !tbaa !20
  call void @set(ptr noundef %15, i32 noundef %17, double noundef %18)
  ret void
}

; Function Attrs: nocallback nofree nosync nounwind willreturn memory(argmem: readwrite)
declare void @llvm.lifetime.end.p0(i64 immarg, ptr captures(none)) #1

; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
declare double @llvm.fabs.f64(double) #2

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal void @finish(ptr noundef %0, i32 noundef %1, i32 noundef %2) #0 {
  %4 = alloca ptr, align 8
  %5 = alloca i32, align 4
  %6 = alloca i32, align 4
  store ptr %0, ptr %4, align 8, !tbaa !6
  store i32 %1, ptr %5, align 4, !tbaa !10
  store i32 %2, ptr %6, align 4, !tbaa !10
  %7 = load ptr, ptr %4, align 8, !tbaa !6
  %8 = getelementptr inbounds nuw %struct.Fpu, ptr %7, i32 0, i32 2
  %9 = load i16, ptr %8, align 2, !tbaa !19
  %10 = zext i16 %9 to i32
  %11 = and i32 %10, -513
  %12 = trunc i32 %11 to i16
  store i16 %12, ptr %8, align 2, !tbaa !19
  %13 = load i32, ptr %5, align 4, !tbaa !10
  %14 = icmp ne i32 %13, 0
  br i1 %14, label %15, label %25

15:                                               ; preds = %3
  %16 = load i32, ptr %6, align 4, !tbaa !10
  %17 = icmp ne i32 %16, 0
  br i1 %17, label %18, label %25

18:                                               ; preds = %15
  %19 = load ptr, ptr %4, align 8, !tbaa !6
  %20 = getelementptr inbounds nuw %struct.Fpu, ptr %19, i32 0, i32 2
  %21 = load i16, ptr %20, align 2, !tbaa !19
  %22 = zext i16 %21 to i32
  %23 = or i32 %22, 512
  %24 = trunc i32 %23 to i16
  store i16 %24, ptr %20, align 2, !tbaa !19
  br label %25

25:                                               ; preds = %18, %15, %3
  %26 = load ptr, ptr %4, align 8, !tbaa !6
  %27 = load i32, ptr %5, align 4, !tbaa !10
  %28 = icmp ne i32 %27, 0
  %29 = zext i1 %28 to i64
  %30 = select i1 %28, i32 32, i32 0
  call void @raise(ptr noundef %26, i32 noundef %30)
  ret void
}

; Function Attrs: nocallback nofree nounwind willreturn memory(argmem: readwrite)
declare void @llvm.memcpy.p0.p0.i64(ptr noalias writeonly captures(none), ptr noalias readonly captures(none), i64, i1 immarg) #3

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal i32 @to_integer(ptr noundef %0, double noundef %1, i32 noundef %2, i32 noundef %3, ptr noundef %4, ptr noundef %5, ptr noundef %6) #0 {
  %8 = alloca i32, align 4
  %9 = alloca ptr, align 8
  %10 = alloca double, align 8
  %11 = alloca i32, align 4
  %12 = alloca i32, align 4
  %13 = alloca ptr, align 8
  %14 = alloca ptr, align 8
  %15 = alloca ptr, align 8
  %16 = alloca i32, align 4
  %17 = alloca double, align 8
  %18 = alloca double, align 8
  %19 = alloca i32, align 4
  store ptr %0, ptr %9, align 8, !tbaa !6
  store double %1, ptr %10, align 8, !tbaa !20
  store i32 %2, ptr %11, align 4, !tbaa !10
  store i32 %3, ptr %12, align 4, !tbaa !10
  store ptr %4, ptr %13, align 8, !tbaa !14
  store ptr %5, ptr %14, align 8, !tbaa !35
  store ptr %6, ptr %15, align 8, !tbaa !35
  call void @llvm.lifetime.start.p0(i64 4, ptr %16) #4
  %20 = load i32, ptr %12, align 4, !tbaa !10
  %21 = icmp ne i32 %20, 0
  br i1 %21, label %22, label %23

22:                                               ; preds = %7
  br label %30

23:                                               ; preds = %7
  %24 = load ptr, ptr %9, align 8, !tbaa !6
  %25 = getelementptr inbounds nuw %struct.Fpu, ptr %24, i32 0, i32 1
  %26 = load i16, ptr %25, align 8, !tbaa !31
  %27 = zext i16 %26 to i32
  %28 = ashr i32 %27, 10
  %29 = and i32 %28, 3
  br label %30

30:                                               ; preds = %23, %22
  %31 = phi i32 [ 3, %22 ], [ %29, %23 ]
  store i32 %31, ptr %16, align 4, !tbaa !10
  call void @llvm.lifetime.start.p0(i64 8, ptr %17) #4
  %32 = load i32, ptr %16, align 4, !tbaa !10
  %33 = icmp eq i32 %32, 0
  br i1 %33, label %34, label %37

34:                                               ; preds = %30
  %35 = load double, ptr %10, align 8, !tbaa !20
  %36 = call double @llvm.roundeven.f64(double %35)
  br label %56

37:                                               ; preds = %30
  %38 = load i32, ptr %16, align 4, !tbaa !10
  %39 = icmp eq i32 %38, 1
  br i1 %39, label %40, label %43

40:                                               ; preds = %37
  %41 = load double, ptr %10, align 8, !tbaa !20
  %42 = call double @llvm.floor.f64(double %41)
  br label %54

43:                                               ; preds = %37
  %44 = load i32, ptr %16, align 4, !tbaa !10
  %45 = icmp eq i32 %44, 2
  br i1 %45, label %46, label %49

46:                                               ; preds = %43
  %47 = load double, ptr %10, align 8, !tbaa !20
  %48 = call double @llvm.ceil.f64(double %47)
  br label %52

49:                                               ; preds = %43
  %50 = load double, ptr %10, align 8, !tbaa !20
  %51 = call double @llvm.trunc.f64(double %50)
  br label %52

52:                                               ; preds = %49, %46
  %53 = phi double [ %48, %46 ], [ %51, %49 ]
  br label %54

54:                                               ; preds = %52, %40
  %55 = phi double [ %42, %40 ], [ %53, %52 ]
  br label %56

56:                                               ; preds = %54, %34
  %57 = phi double [ %36, %34 ], [ %55, %54 ]
  store double %57, ptr %17, align 8, !tbaa !20
  call void @llvm.lifetime.start.p0(i64 8, ptr %18) #4
  %58 = load i32, ptr %11, align 4, !tbaa !10
  %59 = add i32 1023, %58
  %60 = sub i32 %59, 1
  %61 = zext i32 %60 to i64
  %62 = shl i64 %61, 52
  %63 = call double @from_bits(i64 noundef %62)
  store double %63, ptr %18, align 8, !tbaa !20
  %64 = load double, ptr %17, align 8, !tbaa !20
  %65 = load double, ptr %18, align 8, !tbaa !20
  %66 = fneg double %65
  %67 = fcmp oge double %64, %66
  br i1 %67, label %68, label %72

68:                                               ; preds = %56
  %69 = load double, ptr %17, align 8, !tbaa !20
  %70 = load double, ptr %18, align 8, !tbaa !20
  %71 = fcmp olt double %69, %70
  br i1 %71, label %73, label %72

72:                                               ; preds = %68, %56
  store i32 0, ptr %8, align 4
  store i32 1, ptr %19, align 4
  br label %95

73:                                               ; preds = %68
  %74 = load double, ptr %17, align 8, !tbaa !20
  %75 = fptosi double %74 to i64
  %76 = load ptr, ptr %13, align 8, !tbaa !14
  store i64 %75, ptr %76, align 8, !tbaa !12
  %77 = load double, ptr %17, align 8, !tbaa !20
  %78 = load double, ptr %10, align 8, !tbaa !20
  %79 = fcmp une double %77, %78
  %80 = zext i1 %79 to i32
  %81 = load ptr, ptr %14, align 8, !tbaa !35
  store i32 %80, ptr %81, align 4, !tbaa !10
  %82 = load double, ptr %17, align 8, !tbaa !20
  %83 = load double, ptr %10, align 8, !tbaa !20
  %84 = fcmp une double %82, %83
  br i1 %84, label %85, label %91

85:                                               ; preds = %73
  %86 = load double, ptr %17, align 8, !tbaa !20
  %87 = call double @llvm.fabs.f64(double %86)
  %88 = load double, ptr %10, align 8, !tbaa !20
  %89 = call double @llvm.fabs.f64(double %88)
  %90 = fcmp ogt double %87, %89
  br label %91

91:                                               ; preds = %85, %73
  %92 = phi i1 [ false, %73 ], [ %90, %85 ]
  %93 = zext i1 %92 to i32
  %94 = load ptr, ptr %15, align 8, !tbaa !35
  store i32 %93, ptr %94, align 4, !tbaa !10
  store i32 1, ptr %8, align 4
  store i32 1, ptr %19, align 4
  br label %95

95:                                               ; preds = %91, %72
  call void @llvm.lifetime.end.p0(i64 8, ptr %18) #4
  call void @llvm.lifetime.end.p0(i64 8, ptr %17) #4
  call void @llvm.lifetime.end.p0(i64 4, ptr %16) #4
  %96 = load i32, ptr %8, align 4
  ret i32 %96
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal i32 @is_empty(ptr noundef %0, i32 noundef %1) #0 {
  %3 = alloca ptr, align 8
  %4 = alloca i32, align 4
  store ptr %0, ptr %3, align 8, !tbaa !6
  store i32 %1, ptr %4, align 4, !tbaa !10
  %5 = load ptr, ptr %3, align 8, !tbaa !6
  %6 = getelementptr inbounds nuw %struct.Fpu, ptr %5, i32 0, i32 3
  %7 = load i8, ptr %6, align 4, !tbaa !30
  %8 = zext i8 %7 to i32
  %9 = load ptr, ptr %3, align 8, !tbaa !6
  %10 = load i32, ptr %4, align 4, !tbaa !10
  %11 = call i32 @slot(ptr noundef %9, i32 noundef %10)
  %12 = ashr i32 %8, %11
  %13 = and i32 %12, 1
  ret i32 %13
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal i32 @slot(ptr noundef %0, i32 noundef %1) #0 {
  %3 = alloca ptr, align 8
  %4 = alloca i32, align 4
  store ptr %0, ptr %3, align 8, !tbaa !6
  store i32 %1, ptr %4, align 4, !tbaa !10
  %5 = load ptr, ptr %3, align 8, !tbaa !6
  %6 = call i32 @top(ptr noundef %5)
  %7 = load i32, ptr %4, align 4, !tbaa !10
  %8 = add i32 %6, %7
  %9 = and i32 %8, 7
  ret i32 %9
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal void @push_register(ptr noundef %0, i64 noundef %1, i16 noundef zeroext %2) #0 {
  %4 = alloca ptr, align 8
  %5 = alloca i64, align 8
  %6 = alloca i16, align 2
  %7 = alloca i32, align 4
  store ptr %0, ptr %4, align 8, !tbaa !6
  store i64 %1, ptr %5, align 8, !tbaa !12
  store i16 %2, ptr %6, align 2, !tbaa !25
  %8 = load ptr, ptr %4, align 8, !tbaa !6
  %9 = load ptr, ptr %4, align 8, !tbaa !6
  %10 = call i32 @top(ptr noundef %9)
  %11 = add i32 %10, 7
  call void @set_top(ptr noundef %8, i32 noundef %11)
  %12 = load ptr, ptr %4, align 8, !tbaa !6
  %13 = getelementptr inbounds nuw %struct.Fpu, ptr %12, i32 0, i32 2
  %14 = load i16, ptr %13, align 2, !tbaa !19
  %15 = zext i16 %14 to i32
  %16 = and i32 %15, -513
  %17 = trunc i32 %16 to i16
  store i16 %17, ptr %13, align 2, !tbaa !19
  call void @llvm.lifetime.start.p0(i64 4, ptr %7) #4
  %18 = load ptr, ptr %4, align 8, !tbaa !6
  %19 = call i32 @slot(ptr noundef %18, i32 noundef 0)
  store i32 %19, ptr %7, align 4, !tbaa !10
  %20 = load i64, ptr %5, align 8, !tbaa !12
  %21 = load ptr, ptr %4, align 8, !tbaa !6
  %22 = getelementptr inbounds nuw %struct.Fpu, ptr %21, i32 0, i32 0
  %23 = load i32, ptr %7, align 4, !tbaa !10
  %24 = zext i32 %23 to i64
  %25 = getelementptr inbounds nuw [8 x %struct.Register], ptr %22, i64 0, i64 %24
  %26 = getelementptr inbounds nuw %struct.Register, ptr %25, i32 0, i32 0
  store i64 %20, ptr %26, align 8, !tbaa !27
  %27 = load i16, ptr %6, align 2, !tbaa !25
  %28 = load ptr, ptr %4, align 8, !tbaa !6
  %29 = getelementptr inbounds nuw %struct.Fpu, ptr %28, i32 0, i32 0
  %30 = load i32, ptr %7, align 4, !tbaa !10
  %31 = zext i32 %30 to i64
  %32 = getelementptr inbounds nuw [8 x %struct.Register], ptr %29, i64 0, i64 %31
  %33 = getelementptr inbounds nuw %struct.Register, ptr %32, i32 0, i32 1
  store i16 %27, ptr %33, align 8, !tbaa !29
  %34 = load i32, ptr %7, align 4, !tbaa !10
  %35 = shl i32 1, %34
  %36 = xor i32 %35, -1
  %37 = load ptr, ptr %4, align 8, !tbaa !6
  %38 = getelementptr inbounds nuw %struct.Fpu, ptr %37, i32 0, i32 3
  %39 = load i8, ptr %38, align 4, !tbaa !30
  %40 = zext i8 %39 to i32
  %41 = and i32 %40, %36
  %42 = trunc i32 %41 to i8
  store i8 %42, ptr %38, align 4, !tbaa !30
  call void @llvm.lifetime.end.p0(i64 4, ptr %7) #4
  ret void
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal i32 @operate(ptr noundef %0, i32 noundef %1, double noundef %2, double noundef %3, i32 noundef %4, ptr noundef %5, ptr noundef %6, ptr noundef %7) #0 {
  %9 = alloca i32, align 4
  %10 = alloca ptr, align 8
  %11 = alloca i32, align 4
  %12 = alloca double, align 8
  %13 = alloca double, align 8
  %14 = alloca i32, align 4
  %15 = alloca ptr, align 8
  %16 = alloca ptr, align 8
  %17 = alloca ptr, align 8
  %18 = alloca double, align 8
  %19 = alloca double, align 8
  %20 = alloca double, align 8
  %21 = alloca double, align 8
  %22 = alloca i32, align 4
  %23 = alloca i32, align 4
  %24 = alloca i64, align 8
  %25 = alloca i64, align 8
  %26 = alloca i64, align 8
  %27 = alloca i32, align 4
  %28 = alloca i32, align 4
  %29 = alloca double, align 8
  %30 = alloca i32, align 4
  %31 = alloca i64, align 8
  %32 = alloca i64, align 8
  %33 = alloca i32, align 4
  %34 = alloca i64, align 8
  store ptr %0, ptr %10, align 8, !tbaa !6
  store i32 %1, ptr %11, align 4, !tbaa !10
  store double %2, ptr %12, align 8, !tbaa !20
  store double %3, ptr %13, align 8, !tbaa !20
  store i32 %4, ptr %14, align 4, !tbaa !10
  store ptr %5, ptr %15, align 8, !tbaa !32
  store ptr %6, ptr %16, align 8, !tbaa !35
  store ptr %7, ptr %17, align 8, !tbaa !35
  call void @llvm.lifetime.start.p0(i64 8, ptr %18) #4
  call void @llvm.lifetime.start.p0(i64 8, ptr %19) #4
  %35 = load i32, ptr %11, align 4, !tbaa !10
  %36 = icmp eq i32 %35, 0
  br i1 %36, label %43, label %37

37:                                               ; preds = %8
  %38 = load i32, ptr %11, align 4, !tbaa !10
  %39 = icmp eq i32 %38, 4
  br i1 %39, label %43, label %40

40:                                               ; preds = %37
  %41 = load i32, ptr %11, align 4, !tbaa !10
  %42 = icmp eq i32 %41, 5
  br i1 %42, label %43, label %68

43:                                               ; preds = %40, %37, %8
  call void @llvm.lifetime.start.p0(i64 8, ptr %20) #4
  %44 = load i32, ptr %11, align 4, !tbaa !10
  %45 = icmp eq i32 %44, 0
  br i1 %45, label %46, label %48

46:                                               ; preds = %43
  %47 = load double, ptr %13, align 8, !tbaa !20
  br label %51

48:                                               ; preds = %43
  %49 = load double, ptr %13, align 8, !tbaa !20
  %50 = fneg double %49
  br label %51

51:                                               ; preds = %48, %46
  %52 = phi double [ %47, %46 ], [ %50, %48 ]
  store double %52, ptr %20, align 8, !tbaa !20
  %53 = load double, ptr %12, align 8, !tbaa !20
  %54 = load double, ptr %20, align 8, !tbaa !20
  %55 = fadd double %53, %54
  store double %55, ptr %18, align 8, !tbaa !20
  call void @llvm.lifetime.start.p0(i64 8, ptr %21) #4
  %56 = load double, ptr %18, align 8, !tbaa !20
  %57 = load double, ptr %12, align 8, !tbaa !20
  %58 = fsub double %56, %57
  store double %58, ptr %21, align 8, !tbaa !20
  %59 = load double, ptr %12, align 8, !tbaa !20
  %60 = load double, ptr %18, align 8, !tbaa !20
  %61 = load double, ptr %21, align 8, !tbaa !20
  %62 = fsub double %60, %61
  %63 = fsub double %59, %62
  %64 = load double, ptr %20, align 8, !tbaa !20
  %65 = load double, ptr %21, align 8, !tbaa !20
  %66 = fsub double %64, %65
  %67 = fadd double %63, %66
  store double %67, ptr %19, align 8, !tbaa !20
  call void @llvm.lifetime.end.p0(i64 8, ptr %21) #4
  call void @llvm.lifetime.end.p0(i64 8, ptr %20) #4
  br label %117

68:                                               ; preds = %40
  %69 = load i32, ptr %11, align 4, !tbaa !10
  %70 = icmp eq i32 %69, 1
  br i1 %70, label %71, label %80

71:                                               ; preds = %68
  %72 = load double, ptr %12, align 8, !tbaa !20
  %73 = load double, ptr %13, align 8, !tbaa !20
  %74 = fmul double %72, %73
  store double %74, ptr %18, align 8, !tbaa !20
  %75 = load double, ptr %12, align 8, !tbaa !20
  %76 = load double, ptr %13, align 8, !tbaa !20
  %77 = load double, ptr %18, align 8, !tbaa !20
  %78 = fneg double %77
  %79 = call double @llvm.fma.f64(double %75, double %76, double %78)
  store double %79, ptr %19, align 8, !tbaa !20
  br label %116

80:                                               ; preds = %68
  %81 = load i32, ptr %11, align 4, !tbaa !10
  %82 = icmp eq i32 %81, 8
  br i1 %82, label %83, label %95

83:                                               ; preds = %80
  %84 = load double, ptr %12, align 8, !tbaa !20
  %85 = fcmp oge double %84, 0.000000e+00
  br i1 %85, label %87, label %86

86:                                               ; preds = %83
  store i32 0, ptr %9, align 4
  store i32 1, ptr %22, align 4
  br label %338

87:                                               ; preds = %83
  %88 = load double, ptr %12, align 8, !tbaa !20
  %89 = call double @llvm.sqrt.f64(double %88)
  store double %89, ptr %18, align 8, !tbaa !20
  %90 = load double, ptr %18, align 8, !tbaa !20
  %91 = fneg double %90
  %92 = load double, ptr %18, align 8, !tbaa !20
  %93 = load double, ptr %12, align 8, !tbaa !20
  %94 = call double @llvm.fma.f64(double %91, double %92, double %93)
  store double %94, ptr %19, align 8, !tbaa !20
  br label %115

95:                                               ; preds = %80
  %96 = load double, ptr %13, align 8, !tbaa !20
  %97 = fcmp oeq double %96, 0.000000e+00
  br i1 %97, label %98, label %99

98:                                               ; preds = %95
  store i32 0, ptr %9, align 4
  store i32 1, ptr %22, align 4
  br label %338

99:                                               ; preds = %95
  %100 = load double, ptr %12, align 8, !tbaa !20
  %101 = load double, ptr %13, align 8, !tbaa !20
  %102 = fdiv double %100, %101
  store double %102, ptr %18, align 8, !tbaa !20
  %103 = load double, ptr %18, align 8, !tbaa !20
  %104 = fneg double %103
  %105 = load double, ptr %13, align 8, !tbaa !20
  %106 = load double, ptr %12, align 8, !tbaa !20
  %107 = call double @llvm.fma.f64(double %104, double %105, double %106)
  %108 = load double, ptr %13, align 8, !tbaa !20
  %109 = call i64 @to_bits(double noundef %108)
  %110 = lshr i64 %109, 63
  %111 = icmp ne i64 %110, 0
  %112 = zext i1 %111 to i64
  %113 = select i1 %111, double -1.000000e+00, double 1.000000e+00
  %114 = fmul double %107, %113
  store double %114, ptr %19, align 8, !tbaa !20
  br label %115

115:                                              ; preds = %99, %87
  br label %116

116:                                              ; preds = %115, %71
  br label %117

117:                                              ; preds = %116, %51
  call void @llvm.lifetime.start.p0(i64 4, ptr %23) #4
  %118 = load ptr, ptr %10, align 8, !tbaa !6
  %119 = getelementptr inbounds nuw %struct.Fpu, ptr %118, i32 0, i32 1
  %120 = load i16, ptr %119, align 8, !tbaa !31
  %121 = zext i16 %120 to i32
  %122 = ashr i32 %121, 10
  %123 = and i32 %122, 3
  store i32 %123, ptr %23, align 4, !tbaa !10
  call void @llvm.lifetime.start.p0(i64 8, ptr %24) #4
  %124 = load i32, ptr %14, align 4, !tbaa !10
  %125 = sub i32 53, %124
  %126 = zext i32 %125 to i64
  %127 = shl i64 1, %126
  store i64 %127, ptr %24, align 8, !tbaa !12
  call void @llvm.lifetime.start.p0(i64 8, ptr %25) #4
  %128 = load double, ptr %18, align 8, !tbaa !20
  %129 = call i64 @to_bits(double noundef %128)
  store i64 %129, ptr %25, align 8, !tbaa !12
  call void @llvm.lifetime.start.p0(i64 8, ptr %26) #4
  %130 = load i64, ptr %25, align 8, !tbaa !12
  %131 = load i64, ptr %24, align 8, !tbaa !12
  %132 = sub i64 %131, 1
  %133 = and i64 %130, %132
  store i64 %133, ptr %26, align 8, !tbaa !12
  call void @llvm.lifetime.start.p0(i64 4, ptr %27) #4
  %134 = load i64, ptr %25, align 8, !tbaa !12
  %135 = lshr i64 %134, 63
  %136 = trunc i64 %135 to i32
  store i32 %136, ptr %27, align 4, !tbaa !10
  call void @llvm.lifetime.start.p0(i64 4, ptr %28) #4
  %137 = load double, ptr %19, align 8, !tbaa !20
  %138 = fcmp une double %137, 0.000000e+00
  br i1 %138, label %139, label %145

139:                                              ; preds = %117
  %140 = load double, ptr %19, align 8, !tbaa !20
  %141 = fcmp olt double %140, 0.000000e+00
  %142 = zext i1 %141 to i32
  %143 = load i32, ptr %27, align 4, !tbaa !10
  %144 = icmp eq i32 %142, %143
  br label %145

145:                                              ; preds = %139, %117
  %146 = phi i1 [ false, %117 ], [ %144, %139 ]
  %147 = zext i1 %146 to i32
  store i32 %147, ptr %28, align 4, !tbaa !10
  call void @llvm.lifetime.start.p0(i64 8, ptr %29) #4
  %148 = load double, ptr %18, align 8, !tbaa !20
  %149 = fcmp oeq double %148, 0.000000e+00
  br i1 %149, label %150, label %193

150:                                              ; preds = %145
  call void @llvm.lifetime.start.p0(i64 4, ptr %30) #4
  %151 = load i32, ptr %11, align 4, !tbaa !10
  %152 = icmp eq i32 %151, 0
  br i1 %152, label %153, label %160

153:                                              ; preds = %150
  %154 = load double, ptr %12, align 8, !tbaa !20
  %155 = call i64 @to_bits(double noundef %154)
  %156 = load double, ptr %13, align 8, !tbaa !20
  %157 = call i64 @to_bits(double noundef %156)
  %158 = xor i64 %155, %157
  %159 = lshr i64 %158, 63
  br label %180

160:                                              ; preds = %150
  %161 = load i32, ptr %11, align 4, !tbaa !10
  %162 = icmp eq i32 %161, 4
  br i1 %162, label %166, label %163

163:                                              ; preds = %160
  %164 = load i32, ptr %11, align 4, !tbaa !10
  %165 = icmp eq i32 %164, 5
  br i1 %165, label %166, label %176

166:                                              ; preds = %163, %160
  %167 = load double, ptr %12, align 8, !tbaa !20
  %168 = call i64 @to_bits(double noundef %167)
  %169 = load double, ptr %13, align 8, !tbaa !20
  %170 = call i64 @to_bits(double noundef %169)
  %171 = xor i64 %168, %170
  %172 = lshr i64 %171, 63
  %173 = icmp ne i64 %172, 0
  %174 = xor i1 %173, true
  %175 = zext i1 %174 to i32
  br label %177

176:                                              ; preds = %163
  br label %177

177:                                              ; preds = %176, %166
  %178 = phi i32 [ %175, %166 ], [ 0, %176 ]
  %179 = sext i32 %178 to i64
  br label %180

180:                                              ; preds = %177, %153
  %181 = phi i64 [ %159, %153 ], [ %179, %177 ]
  %182 = trunc i64 %181 to i32
  store i32 %182, ptr %30, align 4, !tbaa !10
  %183 = load i32, ptr %30, align 4, !tbaa !10
  %184 = icmp ne i32 %183, 0
  br i1 %184, label %185, label %189

185:                                              ; preds = %180
  %186 = load i32, ptr %23, align 4, !tbaa !10
  %187 = icmp eq i32 %186, 1
  br i1 %187, label %188, label %189

188:                                              ; preds = %185
  br label %191

189:                                              ; preds = %185, %180
  %190 = load double, ptr %18, align 8, !tbaa !20
  br label %191

191:                                              ; preds = %189, %188
  %192 = phi double [ -0.000000e+00, %188 ], [ %190, %189 ]
  store double %192, ptr %29, align 8, !tbaa !20
  call void @llvm.lifetime.end.p0(i64 4, ptr %30) #4
  br label %294

193:                                              ; preds = %145
  %194 = load i64, ptr %26, align 8, !tbaa !12
  %195 = icmp eq i64 %194, 0
  br i1 %195, label %196, label %201

196:                                              ; preds = %193
  %197 = load double, ptr %19, align 8, !tbaa !20
  %198 = fcmp oeq double %197, 0.000000e+00
  br i1 %198, label %199, label %201

199:                                              ; preds = %196
  %200 = load double, ptr %18, align 8, !tbaa !20
  store double %200, ptr %29, align 8, !tbaa !20
  br label %293

201:                                              ; preds = %196, %193
  call void @llvm.lifetime.start.p0(i64 8, ptr %31) #4
  %202 = load i64, ptr %26, align 8, !tbaa !12
  %203 = icmp ne i64 %202, 0
  br i1 %203, label %204, label %208

204:                                              ; preds = %201
  %205 = load i64, ptr %25, align 8, !tbaa !12
  %206 = load i64, ptr %26, align 8, !tbaa !12
  %207 = sub i64 %205, %206
  br label %219

208:                                              ; preds = %201
  %209 = load i32, ptr %28, align 4, !tbaa !10
  %210 = icmp ne i32 %209, 0
  br i1 %210, label %211, label %213

211:                                              ; preds = %208
  %212 = load i64, ptr %25, align 8, !tbaa !12
  br label %217

213:                                              ; preds = %208
  %214 = load i64, ptr %25, align 8, !tbaa !12
  %215 = load i64, ptr %24, align 8, !tbaa !12
  %216 = sub i64 %214, %215
  br label %217

217:                                              ; preds = %213, %211
  %218 = phi i64 [ %212, %211 ], [ %216, %213 ]
  br label %219

219:                                              ; preds = %217, %204
  %220 = phi i64 [ %207, %204 ], [ %218, %217 ]
  store i64 %220, ptr %31, align 8, !tbaa !12
  call void @llvm.lifetime.start.p0(i64 8, ptr %32) #4
  %221 = load i64, ptr %31, align 8, !tbaa !12
  %222 = load i64, ptr %24, align 8, !tbaa !12
  %223 = add i64 %221, %222
  store i64 %223, ptr %32, align 8, !tbaa !12
  call void @llvm.lifetime.start.p0(i64 4, ptr %33) #4
  %224 = load i32, ptr %23, align 4, !tbaa !10
  %225 = icmp eq i32 %224, 0
  br i1 %225, label %226, label %265

226:                                              ; preds = %219
  %227 = load i64, ptr %26, align 8, !tbaa !12
  %228 = icmp ne i64 %227, 0
  br i1 %228, label %229, label %259

229:                                              ; preds = %226
  call void @llvm.lifetime.start.p0(i64 8, ptr %34) #4
  %230 = load i64, ptr %24, align 8, !tbaa !12
  %231 = udiv i64 %230, 2
  store i64 %231, ptr %34, align 8, !tbaa !12
  %232 = load i64, ptr %26, align 8, !tbaa !12
  %233 = load i64, ptr %34, align 8, !tbaa !12
  %234 = icmp ugt i64 %232, %233
  br i1 %234, label %256, label %235

235:                                              ; preds = %229
  %236 = load i64, ptr %26, align 8, !tbaa !12
  %237 = load i64, ptr %34, align 8, !tbaa !12
  %238 = icmp eq i64 %236, %237
  br i1 %238, label %239, label %254

239:                                              ; preds = %235
  %240 = load i32, ptr %28, align 4, !tbaa !10
  %241 = icmp ne i32 %240, 0
  br i1 %241, label %252, label %242

242:                                              ; preds = %239
  %243 = load double, ptr %19, align 8, !tbaa !20
  %244 = fcmp oeq double %243, 0.000000e+00
  br i1 %244, label %245, label %250

245:                                              ; preds = %242
  %246 = load i64, ptr %31, align 8, !tbaa !12
  %247 = load i64, ptr %24, align 8, !tbaa !12
  %248 = and i64 %246, %247
  %249 = icmp ne i64 %248, 0
  br label %250

250:                                              ; preds = %245, %242
  %251 = phi i1 [ false, %242 ], [ %249, %245 ]
  br label %252

252:                                              ; preds = %250, %239
  %253 = phi i1 [ true, %239 ], [ %251, %250 ]
  br label %254

254:                                              ; preds = %252, %235
  %255 = phi i1 [ false, %235 ], [ %253, %252 ]
  br label %256

256:                                              ; preds = %254, %229
  %257 = phi i1 [ true, %229 ], [ %255, %254 ]
  %258 = zext i1 %257 to i32
  store i32 %258, ptr %33, align 4, !tbaa !10
  call void @llvm.lifetime.end.p0(i64 8, ptr %34) #4
  br label %264

259:                                              ; preds = %226
  %260 = load i64, ptr %32, align 8, !tbaa !12
  %261 = load i64, ptr %25, align 8, !tbaa !12
  %262 = icmp eq i64 %260, %261
  %263 = zext i1 %262 to i32
  store i32 %263, ptr %33, align 4, !tbaa !10
  br label %264

264:                                              ; preds = %259, %256
  br label %283

265:                                              ; preds = %219
  %266 = load i32, ptr %23, align 4, !tbaa !10
  %267 = icmp eq i32 %266, 1
  br i1 %267, label %268, label %270

268:                                              ; preds = %265
  %269 = load i32, ptr %27, align 4, !tbaa !10
  br label %281

270:                                              ; preds = %265
  %271 = load i32, ptr %23, align 4, !tbaa !10
  %272 = icmp eq i32 %271, 2
  br i1 %272, label %273, label %278

273:                                              ; preds = %270
  %274 = load i32, ptr %27, align 4, !tbaa !10
  %275 = icmp ne i32 %274, 0
  %276 = xor i1 %275, true
  %277 = zext i1 %276 to i32
  br label %279

278:                                              ; preds = %270
  br label %279

279:                                              ; preds = %278, %273
  %280 = phi i32 [ %277, %273 ], [ 0, %278 ]
  br label %281

281:                                              ; preds = %279, %268
  %282 = phi i32 [ %269, %268 ], [ %280, %279 ]
  store i32 %282, ptr %33, align 4, !tbaa !10
  br label %283

283:                                              ; preds = %281, %264
  %284 = load i32, ptr %33, align 4, !tbaa !10
  %285 = icmp ne i32 %284, 0
  br i1 %285, label %286, label %288

286:                                              ; preds = %283
  %287 = load i64, ptr %32, align 8, !tbaa !12
  br label %290

288:                                              ; preds = %283
  %289 = load i64, ptr %31, align 8, !tbaa !12
  br label %290

290:                                              ; preds = %288, %286
  %291 = phi i64 [ %287, %286 ], [ %289, %288 ]
  %292 = call double @from_bits(i64 noundef %291)
  store double %292, ptr %29, align 8, !tbaa !20
  call void @llvm.lifetime.end.p0(i64 4, ptr %33) #4
  call void @llvm.lifetime.end.p0(i64 8, ptr %32) #4
  call void @llvm.lifetime.end.p0(i64 8, ptr %31) #4
  br label %293

293:                                              ; preds = %290, %199
  br label %294

294:                                              ; preds = %293, %191
  %295 = load double, ptr %29, align 8, !tbaa !20
  %296 = load double, ptr %18, align 8, !tbaa !20
  %297 = fcmp une double %295, %296
  br i1 %297, label %301, label %298

298:                                              ; preds = %294
  %299 = load double, ptr %19, align 8, !tbaa !20
  %300 = fcmp une double %299, 0.000000e+00
  br label %301

301:                                              ; preds = %298, %294
  %302 = phi i1 [ true, %294 ], [ %300, %298 ]
  %303 = zext i1 %302 to i32
  %304 = load ptr, ptr %16, align 8, !tbaa !35
  store i32 %303, ptr %304, align 4, !tbaa !10
  %305 = load ptr, ptr %16, align 8, !tbaa !35
  %306 = load i32, ptr %305, align 4, !tbaa !10
  %307 = icmp ne i32 %306, 0
  br i1 %307, label %308, label %332

308:                                              ; preds = %301
  %309 = load double, ptr %29, align 8, !tbaa !20
  %310 = load double, ptr %18, align 8, !tbaa !20
  %311 = fcmp une double %309, %310
  br i1 %311, label %312, label %319

312:                                              ; preds = %308
  %313 = load double, ptr %29, align 8, !tbaa !20
  %314 = call double @llvm.fabs.f64(double %313)
  %315 = load double, ptr %18, align 8, !tbaa !20
  %316 = call double @llvm.fabs.f64(double %315)
  %317 = fcmp ogt double %314, %316
  %318 = zext i1 %317 to i32
  br label %329

319:                                              ; preds = %308
  %320 = load double, ptr %19, align 8, !tbaa !20
  %321 = fcmp une double %320, 0.000000e+00
  br i1 %321, label %322, label %326

322:                                              ; preds = %319
  %323 = load i32, ptr %28, align 4, !tbaa !10
  %324 = icmp ne i32 %323, 0
  %325 = xor i1 %324, true
  br label %326

326:                                              ; preds = %322, %319
  %327 = phi i1 [ false, %319 ], [ %325, %322 ]
  %328 = zext i1 %327 to i32
  br label %329

329:                                              ; preds = %326, %312
  %330 = phi i32 [ %318, %312 ], [ %328, %326 ]
  %331 = icmp ne i32 %330, 0
  br label %332

332:                                              ; preds = %329, %301
  %333 = phi i1 [ false, %301 ], [ %331, %329 ]
  %334 = zext i1 %333 to i32
  %335 = load ptr, ptr %17, align 8, !tbaa !35
  store i32 %334, ptr %335, align 4, !tbaa !10
  %336 = load double, ptr %29, align 8, !tbaa !20
  %337 = load ptr, ptr %15, align 8, !tbaa !32
  store double %336, ptr %337, align 8, !tbaa !20
  store i32 1, ptr %9, align 4
  store i32 1, ptr %22, align 4
  call void @llvm.lifetime.end.p0(i64 8, ptr %29) #4
  call void @llvm.lifetime.end.p0(i64 4, ptr %28) #4
  call void @llvm.lifetime.end.p0(i64 4, ptr %27) #4
  call void @llvm.lifetime.end.p0(i64 8, ptr %26) #4
  call void @llvm.lifetime.end.p0(i64 8, ptr %25) #4
  call void @llvm.lifetime.end.p0(i64 8, ptr %24) #4
  call void @llvm.lifetime.end.p0(i64 4, ptr %23) #4
  br label %338

338:                                              ; preds = %332, %98, %86
  call void @llvm.lifetime.end.p0(i64 8, ptr %19) #4
  call void @llvm.lifetime.end.p0(i64 8, ptr %18) #4
  %339 = load i32, ptr %9, align 4
  ret i32 %339
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal void @set(ptr noundef %0, i32 noundef %1, double noundef %2) #0 {
  %4 = alloca ptr, align 8
  %5 = alloca i32, align 4
  %6 = alloca double, align 8
  %7 = alloca i64, align 8
  %8 = alloca i32, align 4
  %9 = alloca ptr, align 8
  store ptr %0, ptr %4, align 8, !tbaa !6
  store i32 %1, ptr %5, align 4, !tbaa !10
  store double %2, ptr %6, align 8, !tbaa !20
  call void @llvm.lifetime.start.p0(i64 8, ptr %7) #4
  %10 = load double, ptr %6, align 8, !tbaa !20
  %11 = call i64 @to_bits(double noundef %10)
  store i64 %11, ptr %7, align 8, !tbaa !12
  call void @llvm.lifetime.start.p0(i64 4, ptr %8) #4
  %12 = load i64, ptr %7, align 8, !tbaa !12
  %13 = lshr i64 %12, 63
  %14 = shl i64 %13, 15
  %15 = trunc i64 %14 to i32
  store i32 %15, ptr %8, align 4, !tbaa !10
  call void @llvm.lifetime.start.p0(i64 8, ptr %9) #4
  %16 = load ptr, ptr %4, align 8, !tbaa !6
  %17 = getelementptr inbounds nuw %struct.Fpu, ptr %16, i32 0, i32 0
  %18 = load i32, ptr %5, align 4, !tbaa !10
  %19 = zext i32 %18 to i64
  %20 = getelementptr inbounds nuw [8 x %struct.Register], ptr %17, i64 0, i64 %19
  store ptr %20, ptr %9, align 8, !tbaa !6
  %21 = load i64, ptr %7, align 8, !tbaa !12
  %22 = shl i64 %21, 1
  %23 = icmp eq i64 %22, 0
  br i1 %23, label %24, label %31

24:                                               ; preds = %3
  %25 = load ptr, ptr %9, align 8, !tbaa !6
  %26 = getelementptr inbounds nuw %struct.Register, ptr %25, i32 0, i32 0
  store i64 0, ptr %26, align 8, !tbaa !27
  %27 = load i32, ptr %8, align 4, !tbaa !10
  %28 = trunc i32 %27 to i16
  %29 = load ptr, ptr %9, align 8, !tbaa !6
  %30 = getelementptr inbounds nuw %struct.Register, ptr %29, i32 0, i32 1
  store i16 %28, ptr %30, align 8, !tbaa !29
  br label %48

31:                                               ; preds = %3
  %32 = load i64, ptr %7, align 8, !tbaa !12
  %33 = shl i64 %32, 11
  %34 = or i64 -9223372036854775808, %33
  %35 = load ptr, ptr %9, align 8, !tbaa !6
  %36 = getelementptr inbounds nuw %struct.Register, ptr %35, i32 0, i32 0
  store i64 %34, ptr %36, align 8, !tbaa !27
  %37 = load i32, ptr %8, align 4, !tbaa !10
  %38 = load i64, ptr %7, align 8, !tbaa !12
  %39 = lshr i64 %38, 52
  %40 = and i64 %39, 2047
  %41 = trunc i64 %40 to i32
  %42 = sub nsw i32 %41, 1023
  %43 = add nsw i32 %42, 16383
  %44 = or i32 %37, %43
  %45 = trunc i32 %44 to i16
  %46 = load ptr, ptr %9, align 8, !tbaa !6
  %47 = getelementptr inbounds nuw %struct.Register, ptr %46, i32 0, i32 1
  store i16 %45, ptr %47, align 8, !tbaa !29
  br label %48

48:                                               ; preds = %31, %24
  %49 = load i32, ptr %5, align 4, !tbaa !10
  %50 = shl i32 1, %49
  %51 = xor i32 %50, -1
  %52 = load ptr, ptr %4, align 8, !tbaa !6
  %53 = getelementptr inbounds nuw %struct.Fpu, ptr %52, i32 0, i32 3
  %54 = load i8, ptr %53, align 4, !tbaa !30
  %55 = zext i8 %54 to i32
  %56 = and i32 %55, %51
  %57 = trunc i32 %56 to i8
  store i8 %57, ptr %53, align 4, !tbaa !30
  call void @llvm.lifetime.end.p0(i64 8, ptr %9) #4
  call void @llvm.lifetime.end.p0(i64 4, ptr %8) #4
  call void @llvm.lifetime.end.p0(i64 8, ptr %7) #4
  ret void
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal double @from_bits(i64 noundef %0) #0 {
  %2 = alloca i64, align 8
  %3 = alloca double, align 8
  store i64 %0, ptr %2, align 8, !tbaa !12
  call void @llvm.lifetime.start.p0(i64 8, ptr %3) #4
  call void @llvm.memcpy.p0.p0.i64(ptr align 8 %3, ptr align 8 %2, i64 8, i1 false)
  %4 = load double, ptr %3, align 8, !tbaa !20
  call void @llvm.lifetime.end.p0(i64 8, ptr %3) #4
  ret double %4
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal void @set_top(ptr noundef %0, i32 noundef %1) #0 {
  %3 = alloca ptr, align 8
  %4 = alloca i32, align 4
  store ptr %0, ptr %3, align 8, !tbaa !6
  store i32 %1, ptr %4, align 4, !tbaa !10
  %5 = load ptr, ptr %3, align 8, !tbaa !6
  %6 = getelementptr inbounds nuw %struct.Fpu, ptr %5, i32 0, i32 2
  %7 = load i16, ptr %6, align 2, !tbaa !19
  %8 = zext i16 %7 to i32
  %9 = and i32 %8, -14337
  %10 = load i32, ptr %4, align 4, !tbaa !10
  %11 = and i32 %10, 7
  %12 = shl i32 %11, 11
  %13 = or i32 %9, %12
  %14 = trunc i32 %13 to i16
  %15 = load ptr, ptr %3, align 8, !tbaa !6
  %16 = getelementptr inbounds nuw %struct.Fpu, ptr %15, i32 0, i32 2
  store i16 %14, ptr %16, align 2, !tbaa !19
  ret void
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal i32 @top(ptr noundef %0) #0 {
  %2 = alloca ptr, align 8
  store ptr %0, ptr %2, align 8, !tbaa !6
  %3 = load ptr, ptr %2, align 8, !tbaa !6
  %4 = getelementptr inbounds nuw %struct.Fpu, ptr %3, i32 0, i32 2
  %5 = load i16, ptr %4, align 2, !tbaa !19
  %6 = zext i16 %5 to i32
  %7 = ashr i32 %6, 11
  %8 = and i32 %7, 7
  ret i32 %8
}

; Function Attrs: alwaysinline nounwind ssp uwtable(sync)
define internal void @raise(ptr noundef %0, i32 noundef %1) #0 {
  %3 = alloca ptr, align 8
  %4 = alloca i32, align 4
  store ptr %0, ptr %3, align 8, !tbaa !6
  store i32 %1, ptr %4, align 4, !tbaa !10
  %5 = load i32, ptr %4, align 4, !tbaa !10
  %6 = load ptr, ptr %3, align 8, !tbaa !6
  %7 = getelementptr inbounds nuw %struct.Fpu, ptr %6, i32 0, i32 2
  %8 = load i16, ptr %7, align 2, !tbaa !19
  %9 = zext i16 %8 to i32
  %10 = or i32 %9, %5
  %11 = trunc i32 %10 to i16
  store i16 %11, ptr %7, align 2, !tbaa !19
  %12 = load ptr, ptr %3, align 8, !tbaa !6
  %13 = getelementptr inbounds nuw %struct.Fpu, ptr %12, i32 0, i32 2
  %14 = load i16, ptr %13, align 2, !tbaa !19
  %15 = zext i16 %14 to i32
  %16 = load ptr, ptr %3, align 8, !tbaa !6
  %17 = getelementptr inbounds nuw %struct.Fpu, ptr %16, i32 0, i32 1
  %18 = load i16, ptr %17, align 8, !tbaa !31
  %19 = zext i16 %18 to i32
  %20 = xor i32 %19, -1
  %21 = and i32 %15, %20
  %22 = and i32 %21, 63
  %23 = icmp ne i32 %22, 0
  br i1 %23, label %24, label %31

24:                                               ; preds = %2
  %25 = load ptr, ptr %3, align 8, !tbaa !6
  %26 = getelementptr inbounds nuw %struct.Fpu, ptr %25, i32 0, i32 2
  %27 = load i16, ptr %26, align 2, !tbaa !19
  %28 = zext i16 %27 to i32
  %29 = or i32 %28, 32896
  %30 = trunc i32 %29 to i16
  store i16 %30, ptr %26, align 2, !tbaa !19
  br label %31

31:                                               ; preds = %24, %2
  ret void
}

; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
declare double @llvm.roundeven.f64(double) #2

; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
declare double @llvm.floor.f64(double) #2

; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
declare double @llvm.ceil.f64(double) #2

; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
declare double @llvm.trunc.f64(double) #2

; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
declare double @llvm.fma.f64(double, double, double) #2

; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
declare double @llvm.sqrt.f64(double) #2

attributes #0 = { alwaysinline nounwind ssp uwtable(sync) "frame-pointer"="non-leaf" "no-trapping-math"="true" "probe-stack"="__chkstk_darwin" "stack-protector-buffer-size"="8" "target-cpu"="apple-m1" "target-features"="+aes,+altnzcv,+bti,+ccdp,+ccidx,+ccpp,+complxnum,+crc,+dit,+dotprod,+flagm,+fp-armv8,+fp16fml,+fptoint,+fullfp16,+jsconv,+lse,+neon,+pauth,+perfmon,+predres,+ras,+rcpc,+rdm,+sb,+sha2,+sha3,+specrestrict,+ssbs,+v8.1a,+v8.2a,+v8.3a,+v8.4a,+v8.5a,+v8a" }
attributes #1 = { nocallback nofree nosync nounwind willreturn memory(argmem: readwrite) }
attributes #2 = { nocallback nofree nosync nounwind speculatable willreturn memory(none) }
attributes #3 = { nocallback nofree nounwind willreturn memory(argmem: readwrite) }
attributes #4 = { nounwind }

!llvm.module.flags = !{!0, !1, !2, !3, !4}
!llvm.ident = !{!5}

!0 = !{i32 2, !"SDK Version", [2 x i32] [i32 27, i32 2]}
!1 = !{i32 1, !"wchar_size", i32 4}
!2 = !{i32 8, !"PIC Level", i32 2}
!3 = !{i32 7, !"uwtable", i32 1}
!4 = !{i32 7, !"frame-pointer", i32 1}
!5 = !{!"Apple clang version 21.0.0 (clang-2100.4.1.1)"}
!6 = !{!7, !7, i64 0}
!7 = !{!"any pointer", !8, i64 0}
!8 = !{!"omnipotent char", !9, i64 0}
!9 = !{!"Simple C/C++ TBAA"}
!10 = !{!11, !11, i64 0}
!11 = !{!"int", !8, i64 0}
!12 = !{!13, !13, i64 0}
!13 = !{!"long long", !8, i64 0}
!14 = !{!15, !15, i64 0}
!15 = !{!"p1 long long", !7, i64 0}
!16 = !{!17, !8, i64 136}
!17 = !{!"", !8, i64 0, !18, i64 128, !18, i64 130, !8, i64 132, !8, i64 133, !18, i64 134, !8, i64 136}
!18 = !{!"short", !8, i64 0}
!19 = !{!17, !18, i64 130}
!20 = !{!21, !21, i64 0}
!21 = !{!"double", !8, i64 0}
!22 = !{!23, !23, i64 0}
!23 = !{!"float", !8, i64 0}
!24 = !{i64 0, i64 8, !12, i64 8, i64 2, !25, i64 10, i64 6, !26}
!25 = !{!18, !18, i64 0}
!26 = !{!8, !8, i64 0}
!27 = !{!28, !13, i64 0}
!28 = !{!"", !13, i64 0, !18, i64 8, !8, i64 10}
!29 = !{!28, !18, i64 8}
!30 = !{!17, !8, i64 132}
!31 = !{!17, !18, i64 128}
!32 = !{!33, !33, i64 0}
!33 = !{!"p1 double", !7, i64 0}
!34 = !{!17, !18, i64 134}
!35 = !{!36, !36, i64 0}
!36 = !{!"p1 int", !7, i64 0}
