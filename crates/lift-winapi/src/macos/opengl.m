// OpenGL, which macOS has up to version 4.1 and runs on Metal.
//
// The functions of GL itself are the same ones. What Windows adds to tie a
// context to a window is here.
//
//= ptr wglCreateContext(i64)
//= ptr wglCreateContextAttribsARB(i64, ptr, ptr)
//= i32 wglDeleteContext(ptr)
//= i32 wglMakeCurrent(i64, ptr)
//= ptr wglGetCurrentContext()
//= i64 wglGetCurrentDC()
//= i32 wglShareLists(ptr, ptr) => 1
//= ptr wglGetProcAddress(ptr)
//= ptr wglGetExtensionsStringARB(i64)
//= i32 wglSwapIntervalEXT(i32)
//= i32 ChoosePixelFormat(i64, ptr) => 1
//= i32 SetPixelFormat(i64, i32, ptr) => 1
//= i32 GetPixelFormat(i64) => 1
//= i32 DescribePixelFormat(i64, i32, i32, ptr)
//= i32 SwapBuffers|wglSwapBuffers(i64) = w_SwapBuffers
//
//= void glAccum(i32, float) = glAccum
//= void glActiveShaderProgram(i32, i32) = glActiveShaderProgram
//= void glActiveStencilFaceEXT(i32) = glActiveStencilFaceEXT
//= void glActiveTexture(i32) = glActiveTexture
//= void glActiveTextureARB(i32) = glActiveTextureARB
//= void glAlphaFunc(i32, float) = glAlphaFunc
//= i8 glAreTexturesResident(i32, ptr, ptr) = glAreTexturesResident
//= void glArrayElement(i32) = glArrayElement
//= void glAttachShader(i32, i32) = glAttachShader
//= void glBegin(i32) = glBegin
//= void glBeginConditionalRender(i32, i32) = glBeginConditionalRender
//= void glBeginConditionalRenderNV(i32, i32) = glBeginConditionalRenderNV
//= void glBeginQuery(i32, i32) = glBeginQuery
//= void glBeginQueryARB(i32, i32) = glBeginQueryARB
//= void glBeginQueryIndexed(i32, i32, i32) = glBeginQueryIndexed
//= void glBeginTransformFeedback(i32) = glBeginTransformFeedback
//= void glBeginTransformFeedbackEXT(i32) = glBeginTransformFeedbackEXT
//= void glBindAttribLocation(i32, i32, ptr) = glBindAttribLocation
//= void glBindBuffer(i32, i32) = glBindBuffer
//= void glBindBufferARB(i32, i32) = glBindBufferARB
//= void glBindBufferBase(i32, i32, i32) = glBindBufferBase
//= void glBindBufferBaseEXT(i32, i32, i32) = glBindBufferBaseEXT
//= void glBindBufferOffsetEXT(i32, i32, i32, i64) = glBindBufferOffsetEXT
//= void glBindBufferRange(i32, i32, i32, i64, i64) = glBindBufferRange
//= void glBindBufferRangeEXT(i32, i32, i32, i64, i64) = glBindBufferRangeEXT
//= void glBindFragDataLocation(i32, i32, ptr) = glBindFragDataLocation
//= void glBindFragDataLocationEXT(i32, i32, ptr) = glBindFragDataLocationEXT
//= void glBindFragDataLocationIndexed(i32, i32, i32, ptr) = glBindFragDataLocationIndexed
//= void glBindFramebuffer(i32, i32) = glBindFramebuffer
//= void glBindFramebufferEXT(i32, i32) = glBindFramebufferEXT
//= void glBindProgramARB(i32, i32) = glBindProgramARB
//= void glBindProgramPipeline(i32) = glBindProgramPipeline
//= void glBindRenderbuffer(i32, i32) = glBindRenderbuffer
//= void glBindRenderbufferEXT(i32, i32) = glBindRenderbufferEXT
//= void glBindSampler(i32, i32) = glBindSampler
//= void glBindTexture(i32, i32) = glBindTexture
//= void glBindTransformFeedback(i32, i32) = glBindTransformFeedback
//= void glBindVertexArray(i32) = glBindVertexArray
//= void glBindVertexArrayAPPLE(i32) = glBindVertexArrayAPPLE
//= void glBitmap(i32, i32, float, float, float, float, ptr) = glBitmap
//= void glBlendColor(float, float, float, float) = glBlendColor
//= void glBlendColorEXT(float, float, float, float) = glBlendColorEXT
//= void glBlendEquation(i32) = glBlendEquation
//= void glBlendEquationEXT(i32) = glBlendEquationEXT
//= void glBlendEquationSeparate(i32, i32) = glBlendEquationSeparate
//= void glBlendEquationSeparateATI(i32, i32) = glBlendEquationSeparateATI
//= void glBlendEquationSeparateEXT(i32, i32) = glBlendEquationSeparateEXT
//= void glBlendEquationSeparatei(i32, i32, i32) = glBlendEquationSeparatei
//= void glBlendEquationSeparateiARB(i32, i32, i32) = glBlendEquationSeparateiARB
//= void glBlendEquationi(i32, i32) = glBlendEquationi
//= void glBlendEquationiARB(i32, i32) = glBlendEquationiARB
//= void glBlendFunc(i32, i32) = glBlendFunc
//= void glBlendFuncSeparate(i32, i32, i32, i32) = glBlendFuncSeparate
//= void glBlendFuncSeparateEXT(i32, i32, i32, i32) = glBlendFuncSeparateEXT
//= void glBlendFuncSeparatei(i32, i32, i32, i32, i32) = glBlendFuncSeparatei
//= void glBlendFuncSeparateiARB(i32, i32, i32, i32, i32) = glBlendFuncSeparateiARB
//= void glBlendFunci(i32, i32, i32) = glBlendFunci
//= void glBlendFunciARB(i32, i32, i32) = glBlendFunciARB
//= void glBlitFramebuffer(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32) = glBlitFramebuffer
//= void glBlitFramebufferEXT(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32) = glBlitFramebufferEXT
//= void glBufferData(i32, i64, ptr, i32) = glBufferData
//= void glBufferDataARB(i32, i64, ptr, i32) = glBufferDataARB
//= void glBufferParameteriAPPLE(i32, i32, i32) = glBufferParameteriAPPLE
//= void glBufferSubData(i32, i64, i64, ptr) = glBufferSubData
//= void glBufferSubDataARB(i32, i64, i64, ptr) = glBufferSubDataARB
//= void glCallList(i32) = glCallList
//= void glCallLists(i32, i32, ptr) = glCallLists
//= i32 glCheckFramebufferStatus(i32) = glCheckFramebufferStatus
//= i32 glCheckFramebufferStatusEXT(i32) = glCheckFramebufferStatusEXT
//= void glClampColor(i32, i32) = glClampColor
//= void glClampColorARB(i32, i32) = glClampColorARB
//= void glClear(i32) = glClear
//= void glClearAccum(float, float, float, float) = glClearAccum
//= void glClearBufferfi(i32, i32, float, i32) = glClearBufferfi
//= void glClearBufferfv(i32, i32, ptr) = glClearBufferfv
//= void glClearBufferiv(i32, i32, ptr) = glClearBufferiv
//= void glClearBufferuiv(i32, i32, ptr) = glClearBufferuiv
//= void glClearColor(float, float, float, float) = glClearColor
//= void glClearColorIiEXT(i32, i32, i32, i32) = glClearColorIiEXT
//= void glClearColorIuiEXT(i32, i32, i32, i32) = glClearColorIuiEXT
//= void glClearDepth(double) = glClearDepth
//= void glClearDepthf(float) = glClearDepthf
//= void glClearIndex(float) = glClearIndex
//= void glClearStencil(i32) = glClearStencil
//= void glClientActiveTexture(i32) = glClientActiveTexture
//= void glClientActiveTextureARB(i32) = glClientActiveTextureARB
//= i32 glClientWaitSync(ptr, i32, i64) = glClientWaitSync
//= void glClipPlane(i32, ptr) = glClipPlane
//= void glColor3b(s8, s8, s8) = glColor3b
//= void glColor3bv(ptr) = glColor3bv
//= void glColor3d(double, double, double) = glColor3d
//= void glColor3dv(ptr) = glColor3dv
//= void glColor3f(float, float, float) = glColor3f
//= void glColor3fv(ptr) = glColor3fv
//= void glColor3i(i32, i32, i32) = glColor3i
//= void glColor3iv(ptr) = glColor3iv
//= void glColor3s(s16, s16, s16) = glColor3s
//= void glColor3sv(ptr) = glColor3sv
//= void glColor3ub(i8, i8, i8) = glColor3ub
//= void glColor3ubv(ptr) = glColor3ubv
//= void glColor3ui(i32, i32, i32) = glColor3ui
//= void glColor3uiv(ptr) = glColor3uiv
//= void glColor3us(i16, i16, i16) = glColor3us
//= void glColor3usv(ptr) = glColor3usv
//= void glColor4b(s8, s8, s8, s8) = glColor4b
//= void glColor4bv(ptr) = glColor4bv
//= void glColor4d(double, double, double, double) = glColor4d
//= void glColor4dv(ptr) = glColor4dv
//= void glColor4f(float, float, float, float) = glColor4f
//= void glColor4fv(ptr) = glColor4fv
//= void glColor4i(i32, i32, i32, i32) = glColor4i
//= void glColor4iv(ptr) = glColor4iv
//= void glColor4s(s16, s16, s16, s16) = glColor4s
//= void glColor4sv(ptr) = glColor4sv
//= void glColor4ub(i8, i8, i8, i8) = glColor4ub
//= void glColor4ubv(ptr) = glColor4ubv
//= void glColor4ui(i32, i32, i32, i32) = glColor4ui
//= void glColor4uiv(ptr) = glColor4uiv
//= void glColor4us(i16, i16, i16, i16) = glColor4us
//= void glColor4usv(ptr) = glColor4usv
//= void glColorMask(i8, i8, i8, i8) = glColorMask
//= void glColorMaskIndexedEXT(i32, i8, i8, i8, i8) = glColorMaskIndexedEXT
//= void glColorMaski(i32, i8, i8, i8, i8) = glColorMaski
//= void glColorMaterial(i32, i32) = glColorMaterial
//= void glColorPointer(i32, i32, i32, ptr) = glColorPointer
//= void glColorSubTable(i32, i32, i32, i32, i32, ptr) = glColorSubTable
//= void glColorTable(i32, i32, i32, i32, i32, ptr) = glColorTable
//= void glColorTableParameterfv(i32, i32, ptr) = glColorTableParameterfv
//= void glColorTableParameteriv(i32, i32, ptr) = glColorTableParameteriv
//= void glCompileShader(i32) = glCompileShader
//= void glCompileShaderIncludeARB(i32, i32, ptr, ptr) = glCompileShaderIncludeARB
//= void glCompressedTexImage1D(i32, i32, i32, i32, i32, i32, ptr) = glCompressedTexImage1D
//= void glCompressedTexImage1DARB(i32, i32, i32, i32, i32, i32, ptr) = glCompressedTexImage1DARB
//= void glCompressedTexImage2D(i32, i32, i32, i32, i32, i32, i32, ptr) = glCompressedTexImage2D
//= void glCompressedTexImage2DARB(i32, i32, i32, i32, i32, i32, i32, ptr) = glCompressedTexImage2DARB
//= void glCompressedTexImage3D(i32, i32, i32, i32, i32, i32, i32, i32, ptr) = glCompressedTexImage3D
//= void glCompressedTexImage3DARB(i32, i32, i32, i32, i32, i32, i32, i32, ptr) = glCompressedTexImage3DARB
//= void glCompressedTexSubImage1D(i32, i32, i32, i32, i32, i32, ptr) = glCompressedTexSubImage1D
//= void glCompressedTexSubImage1DARB(i32, i32, i32, i32, i32, i32, ptr) = glCompressedTexSubImage1DARB
//= void glCompressedTexSubImage2D(i32, i32, i32, i32, i32, i32, i32, i32, ptr) = glCompressedTexSubImage2D
//= void glCompressedTexSubImage2DARB(i32, i32, i32, i32, i32, i32, i32, i32, ptr) = glCompressedTexSubImage2DARB
//= void glCompressedTexSubImage3D(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr) = glCompressedTexSubImage3D
//= void glCompressedTexSubImage3DARB(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr) = glCompressedTexSubImage3DARB
//= void glConvolutionFilter1D(i32, i32, i32, i32, i32, ptr) = glConvolutionFilter1D
//= void glConvolutionFilter2D(i32, i32, i32, i32, i32, i32, ptr) = glConvolutionFilter2D
//= void glConvolutionParameterf(i32, i32, float) = glConvolutionParameterf
//= void glConvolutionParameterfv(i32, i32, ptr) = glConvolutionParameterfv
//= void glConvolutionParameteri(i32, i32, i32) = glConvolutionParameteri
//= void glConvolutionParameteriv(i32, i32, ptr) = glConvolutionParameteriv
//= void glCopyBufferSubData(i32, i32, i64, i64, i64) = glCopyBufferSubData
//= void glCopyColorSubTable(i32, i32, i32, i32, i32) = glCopyColorSubTable
//= void glCopyColorTable(i32, i32, i32, i32, i32) = glCopyColorTable
//= void glCopyConvolutionFilter1D(i32, i32, i32, i32, i32) = glCopyConvolutionFilter1D
//= void glCopyConvolutionFilter2D(i32, i32, i32, i32, i32, i32) = glCopyConvolutionFilter2D
//= void glCopyPixels(i32, i32, i32, i32, i32) = glCopyPixels
//= void glCopyTexImage1D(i32, i32, i32, i32, i32, i32, i32) = glCopyTexImage1D
//= void glCopyTexImage2D(i32, i32, i32, i32, i32, i32, i32, i32) = glCopyTexImage2D
//= void glCopyTexSubImage1D(i32, i32, i32, i32, i32, i32) = glCopyTexSubImage1D
//= void glCopyTexSubImage2D(i32, i32, i32, i32, i32, i32, i32, i32) = glCopyTexSubImage2D
//= void glCopyTexSubImage3D(i32, i32, i32, i32, i32, i32, i32, i32, i32) = glCopyTexSubImage3D
//= i32 glCreateProgram() = glCreateProgram
//= i32 glCreateShader(i32) = glCreateShader
//= i32 glCreateShaderProgramv(i32, i32, ptr) = glCreateShaderProgramv
//= void glCullFace(i32) = glCullFace
//= void glDeleteBuffers(i32, ptr) = glDeleteBuffers
//= void glDeleteBuffersARB(i32, ptr) = glDeleteBuffersARB
//= void glDeleteFencesAPPLE(i32, ptr) = glDeleteFencesAPPLE
//= void glDeleteFramebuffers(i32, ptr) = glDeleteFramebuffers
//= void glDeleteFramebuffersEXT(i32, ptr) = glDeleteFramebuffersEXT
//= void glDeleteLists(i32, i32) = glDeleteLists
//= void glDeleteNamedStringARB(i32, ptr) = glDeleteNamedStringARB
//= void glDeleteProgram(i32) = glDeleteProgram
//= void glDeleteProgramPipelines(i32, ptr) = glDeleteProgramPipelines
//= void glDeleteProgramsARB(i32, ptr) = glDeleteProgramsARB
//= void glDeleteQueries(i32, ptr) = glDeleteQueries
//= void glDeleteQueriesARB(i32, ptr) = glDeleteQueriesARB
//= void glDeleteRenderbuffers(i32, ptr) = glDeleteRenderbuffers
//= void glDeleteRenderbuffersEXT(i32, ptr) = glDeleteRenderbuffersEXT
//= void glDeleteSamplers(i32, ptr) = glDeleteSamplers
//= void glDeleteShader(i32) = glDeleteShader
//= void glDeleteSync(ptr) = glDeleteSync
//= void glDeleteTextures(i32, ptr) = glDeleteTextures
//= void glDeleteTransformFeedbacks(i32, ptr) = glDeleteTransformFeedbacks
//= void glDeleteVertexArrays(i32, ptr) = glDeleteVertexArrays
//= void glDeleteVertexArraysAPPLE(i32, ptr) = glDeleteVertexArraysAPPLE
//= void glDepthBoundsEXT(double, double) = glDepthBoundsEXT
//= void glDepthFunc(i32) = glDepthFunc
//= void glDepthMask(i8) = glDepthMask
//= void glDepthRange(double, double) = glDepthRange
//= void glDepthRangeArrayv(i32, i32, ptr) = glDepthRangeArrayv
//= void glDepthRangeIndexed(i32, double, double) = glDepthRangeIndexed
//= void glDepthRangef(float, float) = glDepthRangef
//= void glDetachShader(i32, i32) = glDetachShader
//= void glDisable(i32) = glDisable
//= void glDisableClientState(i32) = glDisableClientState
//= void glDisableIndexedEXT(i32, i32) = glDisableIndexedEXT
//= void glDisableVertexAttribAPPLE(i32, i32) = glDisableVertexAttribAPPLE
//= void glDisableVertexAttribArray(i32) = glDisableVertexAttribArray
//= void glDisableVertexAttribArrayARB(i32) = glDisableVertexAttribArrayARB
//= void glDisablei(i32, i32) = glDisablei
//= void glDrawArrays(i32, i32, i32) = glDrawArrays
//= void glDrawArraysIndirect(i32, ptr) = glDrawArraysIndirect
//= void glDrawArraysInstanced(i32, i32, i32, i32) = glDrawArraysInstanced
//= void glDrawArraysInstancedARB(i32, i32, i32, i32) = glDrawArraysInstancedARB
//= void glDrawBuffer(i32) = glDrawBuffer
//= void glDrawBuffers(i32, ptr) = glDrawBuffers
//= void glDrawBuffersARB(i32, ptr) = glDrawBuffersARB
//= void glDrawElementArrayAPPLE(i32, i32, i32) = glDrawElementArrayAPPLE
//= void glDrawElements(i32, i32, i32, ptr) = glDrawElements
//= void glDrawElementsBaseVertex(i32, i32, i32, ptr, i32) = glDrawElementsBaseVertex
//= void glDrawElementsIndirect(i32, i32, ptr) = glDrawElementsIndirect
//= void glDrawElementsInstanced(i32, i32, i32, ptr, i32) = glDrawElementsInstanced
//= void glDrawElementsInstancedARB(i32, i32, i32, ptr, i32) = glDrawElementsInstancedARB
//= void glDrawElementsInstancedBaseVertex(i32, i32, i32, ptr, i32, i32) = glDrawElementsInstancedBaseVertex
//= void glDrawPixels(i32, i32, i32, i32, ptr) = glDrawPixels
//= void glDrawRangeElementArrayAPPLE(i32, i32, i32, i32, i32) = glDrawRangeElementArrayAPPLE
//= void glDrawRangeElements(i32, i32, i32, i32, i32, ptr) = glDrawRangeElements
//= void glDrawRangeElementsBaseVertex(i32, i32, i32, i32, i32, ptr, i32) = glDrawRangeElementsBaseVertex
//= void glDrawRangeElementsEXT(i32, i32, i32, i32, i32, ptr) = glDrawRangeElementsEXT
//= void glDrawTransformFeedback(i32, i32) = glDrawTransformFeedback
//= void glDrawTransformFeedbackStream(i32, i32, i32) = glDrawTransformFeedbackStream
//= void glEdgeFlag(i8) = glEdgeFlag
//= void glEdgeFlagPointer(i32, ptr) = glEdgeFlagPointer
//= void glEdgeFlagv(ptr) = glEdgeFlagv
//= void glElementPointerAPPLE(i32, ptr) = glElementPointerAPPLE
//= void glEnable(i32) = glEnable
//= void glEnableClientState(i32) = glEnableClientState
//= void glEnableIndexedEXT(i32, i32) = glEnableIndexedEXT
//= void glEnableVertexAttribAPPLE(i32, i32) = glEnableVertexAttribAPPLE
//= void glEnableVertexAttribArray(i32) = glEnableVertexAttribArray
//= void glEnableVertexAttribArrayARB(i32) = glEnableVertexAttribArrayARB
//= void glEnablei(i32, i32) = glEnablei
//= void glEnd() = glEnd
//= void glEndConditionalRender() = glEndConditionalRender
//= void glEndConditionalRenderNV() = glEndConditionalRenderNV
//= void glEndList() = glEndList
//= void glEndQuery(i32) = glEndQuery
//= void glEndQueryARB(i32) = glEndQueryARB
//= void glEndQueryIndexed(i32, i32) = glEndQueryIndexed
//= void glEndTransformFeedback() = glEndTransformFeedback
//= void glEndTransformFeedbackEXT() = glEndTransformFeedbackEXT
//= void glEvalCoord1d(double) = glEvalCoord1d
//= void glEvalCoord1dv(ptr) = glEvalCoord1dv
//= void glEvalCoord1f(float) = glEvalCoord1f
//= void glEvalCoord1fv(ptr) = glEvalCoord1fv
//= void glEvalCoord2d(double, double) = glEvalCoord2d
//= void glEvalCoord2dv(ptr) = glEvalCoord2dv
//= void glEvalCoord2f(float, float) = glEvalCoord2f
//= void glEvalCoord2fv(ptr) = glEvalCoord2fv
//= void glEvalMesh1(i32, i32, i32) = glEvalMesh1
//= void glEvalMesh2(i32, i32, i32, i32, i32) = glEvalMesh2
//= void glEvalPoint1(i32) = glEvalPoint1
//= void glEvalPoint2(i32, i32) = glEvalPoint2
//= void glFeedbackBuffer(i32, i32, ptr) = glFeedbackBuffer
//= ptr glFenceSync(i32, i32) = glFenceSync
//= void glFinish() = glFinish
//= void glFinishFenceAPPLE(i32) = glFinishFenceAPPLE
//= void glFinishObjectAPPLE(i32, i32) = glFinishObjectAPPLE
//= void glFinishRenderAPPLE() = glFinishRenderAPPLE
//= void glFlush() = glFlush
//= void glFlushMappedBufferRange(i32, i64, i64) = glFlushMappedBufferRange
//= void glFlushMappedBufferRangeAPPLE(i32, i64, i64) = glFlushMappedBufferRangeAPPLE
//= void glFlushRenderAPPLE() = glFlushRenderAPPLE
//= void glFlushVertexArrayRangeAPPLE(i32, ptr) = glFlushVertexArrayRangeAPPLE
//= void glFogCoordPointer(i32, i32, ptr) = glFogCoordPointer
//= void glFogCoordPointerEXT(i32, i32, ptr) = glFogCoordPointerEXT
//= void glFogCoordd(double) = glFogCoordd
//= void glFogCoorddEXT(double) = glFogCoorddEXT
//= void glFogCoorddv(ptr) = glFogCoorddv
//= void glFogCoorddvEXT(ptr) = glFogCoorddvEXT
//= void glFogCoordf(float) = glFogCoordf
//= void glFogCoordfEXT(float) = glFogCoordfEXT
//= void glFogCoordfv(ptr) = glFogCoordfv
//= void glFogCoordfvEXT(ptr) = glFogCoordfvEXT
//= void glFogf(i32, float) = glFogf
//= void glFogfv(i32, ptr) = glFogfv
//= void glFogi(i32, i32) = glFogi
//= void glFogiv(i32, ptr) = glFogiv
//= void glFramebufferRenderbuffer(i32, i32, i32, i32) = glFramebufferRenderbuffer
//= void glFramebufferRenderbufferEXT(i32, i32, i32, i32) = glFramebufferRenderbufferEXT
//= void glFramebufferTexture(i32, i32, i32, i32) = glFramebufferTexture
//= void glFramebufferTexture1D(i32, i32, i32, i32, i32) = glFramebufferTexture1D
//= void glFramebufferTexture1DEXT(i32, i32, i32, i32, i32) = glFramebufferTexture1DEXT
//= void glFramebufferTexture2D(i32, i32, i32, i32, i32) = glFramebufferTexture2D
//= void glFramebufferTexture2DEXT(i32, i32, i32, i32, i32) = glFramebufferTexture2DEXT
//= void glFramebufferTexture3D(i32, i32, i32, i32, i32, i32) = glFramebufferTexture3D
//= void glFramebufferTexture3DEXT(i32, i32, i32, i32, i32, i32) = glFramebufferTexture3DEXT
//= void glFramebufferTextureEXT(i32, i32, i32, i32) = glFramebufferTextureEXT
//= void glFramebufferTextureFaceEXT(i32, i32, i32, i32, i32) = glFramebufferTextureFaceEXT
//= void glFramebufferTextureLayer(i32, i32, i32, i32, i32) = glFramebufferTextureLayer
//= void glFramebufferTextureLayerEXT(i32, i32, i32, i32, i32) = glFramebufferTextureLayerEXT
//= void glFrontFace(i32) = glFrontFace
//= void glFrustum(double, double, double, double, double, double) = glFrustum
//= void glGenBuffers(i32, ptr) = glGenBuffers
//= void glGenBuffersARB(i32, ptr) = glGenBuffersARB
//= void glGenFencesAPPLE(i32, ptr) = glGenFencesAPPLE
//= void glGenFramebuffers(i32, ptr) = glGenFramebuffers
//= void glGenFramebuffersEXT(i32, ptr) = glGenFramebuffersEXT
//= i32 glGenLists(i32) = glGenLists
//= void glGenProgramPipelines(i32, ptr) = glGenProgramPipelines
//= void glGenProgramsARB(i32, ptr) = glGenProgramsARB
//= void glGenQueries(i32, ptr) = glGenQueries
//= void glGenQueriesARB(i32, ptr) = glGenQueriesARB
//= void glGenRenderbuffers(i32, ptr) = glGenRenderbuffers
//= void glGenRenderbuffersEXT(i32, ptr) = glGenRenderbuffersEXT
//= void glGenSamplers(i32, ptr) = glGenSamplers
//= void glGenTextures(i32, ptr) = glGenTextures
//= void glGenTransformFeedbacks(i32, ptr) = glGenTransformFeedbacks
//= void glGenVertexArrays(i32, ptr) = glGenVertexArrays
//= void glGenVertexArraysAPPLE(i32, ptr) = glGenVertexArraysAPPLE
//= void glGenerateMipmap(i32) = glGenerateMipmap
//= void glGenerateMipmapEXT(i32) = glGenerateMipmapEXT
//= void glGetActiveAttrib(i32, i32, i32, ptr, ptr, ptr, ptr) = glGetActiveAttrib
//= void glGetActiveSubroutineName(i32, i32, i32, i32, ptr, ptr) = glGetActiveSubroutineName
//= void glGetActiveSubroutineUniformName(i32, i32, i32, i32, ptr, ptr) = glGetActiveSubroutineUniformName
//= void glGetActiveSubroutineUniformiv(i32, i32, i32, i32, ptr) = glGetActiveSubroutineUniformiv
//= void glGetActiveUniform(i32, i32, i32, ptr, ptr, ptr, ptr) = glGetActiveUniform
//= void glGetActiveUniformBlockName(i32, i32, i32, ptr, ptr) = glGetActiveUniformBlockName
//= void glGetActiveUniformBlockiv(i32, i32, i32, ptr) = glGetActiveUniformBlockiv
//= void glGetActiveUniformName(i32, i32, i32, ptr, ptr) = glGetActiveUniformName
//= void glGetActiveUniformsiv(i32, i32, ptr, i32, ptr) = glGetActiveUniformsiv
//= void glGetAttachedShaders(i32, i32, ptr, ptr) = glGetAttachedShaders
//= i32 glGetAttribLocation(i32, ptr) = glGetAttribLocation
//= void glGetBooleanIndexedvEXT(i32, i32, ptr) = glGetBooleanIndexedvEXT
//= void glGetBooleani_v(i32, i32, ptr) = glGetBooleani_v
//= void glGetBooleanv(i32, ptr) = glGetBooleanv
//= void glGetBufferParameteri64v(i32, i32, ptr) = glGetBufferParameteri64v
//= void glGetBufferParameteriv(i32, i32, ptr) = glGetBufferParameteriv
//= void glGetBufferParameterivARB(i32, i32, ptr) = glGetBufferParameterivARB
//= void glGetBufferPointerv(i32, i32, ptr) = glGetBufferPointerv
//= void glGetBufferPointervARB(i32, i32, ptr) = glGetBufferPointervARB
//= void glGetBufferSubData(i32, i64, i64, ptr) = glGetBufferSubData
//= void glGetBufferSubDataARB(i32, i64, i64, ptr) = glGetBufferSubDataARB
//= void glGetClipPlane(i32, ptr) = glGetClipPlane
//= void glGetColorTable(i32, i32, i32, ptr) = glGetColorTable
//= void glGetColorTableParameterfv(i32, i32, ptr) = glGetColorTableParameterfv
//= void glGetColorTableParameteriv(i32, i32, ptr) = glGetColorTableParameteriv
//= void glGetCompressedTexImage(i32, i32, ptr) = glGetCompressedTexImage
//= void glGetCompressedTexImageARB(i32, i32, ptr) = glGetCompressedTexImageARB
//= void glGetConvolutionFilter(i32, i32, i32, ptr) = glGetConvolutionFilter
//= void glGetConvolutionParameterfv(i32, i32, ptr) = glGetConvolutionParameterfv
//= void glGetConvolutionParameteriv(i32, i32, ptr) = glGetConvolutionParameteriv
//= void glGetDoublei_v(i32, i32, ptr) = glGetDoublei_v
//= void glGetDoublev(i32, ptr) = glGetDoublev
//= i32 glGetError() = glGetError
//= void glGetFloati_v(i32, i32, ptr) = glGetFloati_v
//= void glGetFloatv(i32, ptr) = glGetFloatv
//= i32 glGetFragDataIndex(i32, ptr) = glGetFragDataIndex
//= i32 glGetFragDataLocation(i32, ptr) = glGetFragDataLocation
//= i32 glGetFragDataLocationEXT(i32, ptr) = glGetFragDataLocationEXT
//= void glGetFramebufferAttachmentParameteriv(i32, i32, i32, ptr) = glGetFramebufferAttachmentParameteriv
//= void glGetFramebufferAttachmentParameterivEXT(i32, i32, i32, ptr) = glGetFramebufferAttachmentParameterivEXT
//= void glGetHistogram(i32, i8, i32, i32, ptr) = glGetHistogram
//= void glGetHistogramParameterfv(i32, i32, ptr) = glGetHistogramParameterfv
//= void glGetHistogramParameteriv(i32, i32, ptr) = glGetHistogramParameteriv
//= void glGetInteger64i_v(i32, i32, ptr) = glGetInteger64i_v
//= void glGetInteger64v(i32, ptr) = glGetInteger64v
//= void glGetIntegerIndexedvEXT(i32, i32, ptr) = glGetIntegerIndexedvEXT
//= void glGetIntegeri_v(i32, i32, ptr) = glGetIntegeri_v
//= void glGetIntegerv(i32, ptr) = glGetIntegerv
//= void glGetInternalformativ(i32, i32, i32, i32, ptr) = glGetInternalformativ
//= void glGetLightfv(i32, i32, ptr) = glGetLightfv
//= void glGetLightiv(i32, i32, ptr) = glGetLightiv
//= void glGetMapdv(i32, i32, ptr) = glGetMapdv
//= void glGetMapfv(i32, i32, ptr) = glGetMapfv
//= void glGetMapiv(i32, i32, ptr) = glGetMapiv
//= void glGetMaterialfv(i32, i32, ptr) = glGetMaterialfv
//= void glGetMaterialiv(i32, i32, ptr) = glGetMaterialiv
//= void glGetMinmax(i32, i8, i32, i32, ptr) = glGetMinmax
//= void glGetMinmaxParameterfv(i32, i32, ptr) = glGetMinmaxParameterfv
//= void glGetMinmaxParameteriv(i32, i32, ptr) = glGetMinmaxParameteriv
//= void glGetMultisamplefv(i32, i32, ptr) = glGetMultisamplefv
//= void glGetNamedStringARB(i32, ptr, i32, ptr, ptr) = glGetNamedStringARB
//= void glGetNamedStringivARB(i32, ptr, i32, ptr) = glGetNamedStringivARB
//= void glGetObjectLabelEXT(i32, i32, i32, ptr, ptr) = glGetObjectLabelEXT
//= void glGetObjectParameterivAPPLE(i32, i32, i32, ptr) = glGetObjectParameterivAPPLE
//= void glGetPixelMapfv(i32, ptr) = glGetPixelMapfv
//= void glGetPixelMapuiv(i32, ptr) = glGetPixelMapuiv
//= void glGetPixelMapusv(i32, ptr) = glGetPixelMapusv
//= void glGetPointerv(i32, ptr) = glGetPointerv
//= void glGetPolygonStipple(ptr) = glGetPolygonStipple
//= void glGetProgramBinary(i32, i32, ptr, ptr, ptr) = glGetProgramBinary
//= void glGetProgramEnvParameterdvARB(i32, i32, ptr) = glGetProgramEnvParameterdvARB
//= void glGetProgramEnvParameterfvARB(i32, i32, ptr) = glGetProgramEnvParameterfvARB
//= void glGetProgramInfoLog(i32, i32, ptr, ptr) = glGetProgramInfoLog
//= void glGetProgramLocalParameterdvARB(i32, i32, ptr) = glGetProgramLocalParameterdvARB
//= void glGetProgramLocalParameterfvARB(i32, i32, ptr) = glGetProgramLocalParameterfvARB
//= void glGetProgramPipelineInfoLog(i32, i32, ptr, ptr) = glGetProgramPipelineInfoLog
//= void glGetProgramPipelineiv(i32, i32, ptr) = glGetProgramPipelineiv
//= void glGetProgramStageiv(i32, i32, i32, ptr) = glGetProgramStageiv
//= void glGetProgramStringARB(i32, i32, ptr) = glGetProgramStringARB
//= void glGetProgramiv(i32, i32, ptr) = glGetProgramiv
//= void glGetProgramivARB(i32, i32, ptr) = glGetProgramivARB
//= void glGetQueryIndexediv(i32, i32, i32, ptr) = glGetQueryIndexediv
//= void glGetQueryObjecti64v(i32, i32, ptr) = glGetQueryObjecti64v
//= void glGetQueryObjecti64vEXT(i32, i32, ptr) = glGetQueryObjecti64vEXT
//= void glGetQueryObjectiv(i32, i32, ptr) = glGetQueryObjectiv
//= void glGetQueryObjectivARB(i32, i32, ptr) = glGetQueryObjectivARB
//= void glGetQueryObjectui64v(i32, i32, ptr) = glGetQueryObjectui64v
//= void glGetQueryObjectui64vEXT(i32, i32, ptr) = glGetQueryObjectui64vEXT
//= void glGetQueryObjectuiv(i32, i32, ptr) = glGetQueryObjectuiv
//= void glGetQueryObjectuivARB(i32, i32, ptr) = glGetQueryObjectuivARB
//= void glGetQueryiv(i32, i32, ptr) = glGetQueryiv
//= void glGetQueryivARB(i32, i32, ptr) = glGetQueryivARB
//= void glGetRenderbufferParameteriv(i32, i32, ptr) = glGetRenderbufferParameteriv
//= void glGetRenderbufferParameterivEXT(i32, i32, ptr) = glGetRenderbufferParameterivEXT
//= void glGetSamplerParameterIiv(i32, i32, ptr) = glGetSamplerParameterIiv
//= void glGetSamplerParameterIuiv(i32, i32, ptr) = glGetSamplerParameterIuiv
//= void glGetSamplerParameterfv(i32, i32, ptr) = glGetSamplerParameterfv
//= void glGetSamplerParameteriv(i32, i32, ptr) = glGetSamplerParameteriv
//= void glGetSeparableFilter(i32, i32, i32, ptr, ptr, ptr) = glGetSeparableFilter
//= void glGetShaderInfoLog(i32, i32, ptr, ptr) = glGetShaderInfoLog
//= void glGetShaderPrecisionFormat(i32, i32, ptr, ptr) = glGetShaderPrecisionFormat
//= void glGetShaderSource(i32, i32, ptr, ptr) = glGetShaderSource
//= void glGetShaderiv(i32, i32, ptr) = glGetShaderiv
//= ptr glGetString(i32) = glGetString
//= ptr glGetStringi(i32, i32) = glGetStringi
//= i32 glGetSubroutineIndex(i32, i32, ptr) = glGetSubroutineIndex
//= i32 glGetSubroutineUniformLocation(i32, i32, ptr) = glGetSubroutineUniformLocation
//= void glGetSynciv(ptr, i32, i32, ptr, ptr) = glGetSynciv
//= void glGetTexEnvfv(i32, i32, ptr) = glGetTexEnvfv
//= void glGetTexEnviv(i32, i32, ptr) = glGetTexEnviv
//= void glGetTexGendv(i32, i32, ptr) = glGetTexGendv
//= void glGetTexGenfv(i32, i32, ptr) = glGetTexGenfv
//= void glGetTexGeniv(i32, i32, ptr) = glGetTexGeniv
//= void glGetTexImage(i32, i32, i32, i32, ptr) = glGetTexImage
//= void glGetTexLevelParameterfv(i32, i32, i32, ptr) = glGetTexLevelParameterfv
//= void glGetTexLevelParameteriv(i32, i32, i32, ptr) = glGetTexLevelParameteriv
//= void glGetTexParameterIiv(i32, i32, ptr) = glGetTexParameterIiv
//= void glGetTexParameterIivEXT(i32, i32, ptr) = glGetTexParameterIivEXT
//= void glGetTexParameterIuiv(i32, i32, ptr) = glGetTexParameterIuiv
//= void glGetTexParameterIuivEXT(i32, i32, ptr) = glGetTexParameterIuivEXT
//= void glGetTexParameterPointervAPPLE(i32, i32, ptr) = glGetTexParameterPointervAPPLE
//= void glGetTexParameterfv(i32, i32, ptr) = glGetTexParameterfv
//= void glGetTexParameteriv(i32, i32, ptr) = glGetTexParameteriv
//= void glGetTransformFeedbackVarying(i32, i32, i32, ptr, ptr, ptr, ptr) = glGetTransformFeedbackVarying
//= void glGetTransformFeedbackVaryingEXT(i32, i32, i32, ptr, ptr, ptr, ptr) = glGetTransformFeedbackVaryingEXT
//= i32 glGetUniformBlockIndex(i32, ptr) = glGetUniformBlockIndex
//= i32 glGetUniformBufferSizeEXT(i32, i32) = glGetUniformBufferSizeEXT
//= void glGetUniformIndices(i32, i32, ptr, ptr) = glGetUniformIndices
//= i32 glGetUniformLocation(i32, ptr) = glGetUniformLocation
//= i64 glGetUniformOffsetEXT(i32, i32) = glGetUniformOffsetEXT
//= void glGetUniformSubroutineuiv(i32, i32, ptr) = glGetUniformSubroutineuiv
//= void glGetUniformdv(i32, i32, ptr) = glGetUniformdv
//= void glGetUniformfv(i32, i32, ptr) = glGetUniformfv
//= void glGetUniformiv(i32, i32, ptr) = glGetUniformiv
//= void glGetUniformuiv(i32, i32, ptr) = glGetUniformuiv
//= void glGetUniformuivEXT(i32, i32, ptr) = glGetUniformuivEXT
//= void glGetVertexAttribIiv(i32, i32, ptr) = glGetVertexAttribIiv
//= void glGetVertexAttribIivEXT(i32, i32, ptr) = glGetVertexAttribIivEXT
//= void glGetVertexAttribIuiv(i32, i32, ptr) = glGetVertexAttribIuiv
//= void glGetVertexAttribIuivEXT(i32, i32, ptr) = glGetVertexAttribIuivEXT
//= void glGetVertexAttribLdv(i32, i32, ptr) = glGetVertexAttribLdv
//= void glGetVertexAttribPointerv(i32, i32, ptr) = glGetVertexAttribPointerv
//= void glGetVertexAttribPointervARB(i32, i32, ptr) = glGetVertexAttribPointervARB
//= void glGetVertexAttribdv(i32, i32, ptr) = glGetVertexAttribdv
//= void glGetVertexAttribdvARB(i32, i32, ptr) = glGetVertexAttribdvARB
//= void glGetVertexAttribfv(i32, i32, ptr) = glGetVertexAttribfv
//= void glGetVertexAttribfvARB(i32, i32, ptr) = glGetVertexAttribfvARB
//= void glGetVertexAttribiv(i32, i32, ptr) = glGetVertexAttribiv
//= void glGetVertexAttribivARB(i32, i32, ptr) = glGetVertexAttribivARB
//= void glHint(i32, i32) = glHint
//= void glHistogram(i32, i32, i32, i8) = glHistogram
//= void glIndexMask(i32) = glIndexMask
//= void glIndexPointer(i32, i32, ptr) = glIndexPointer
//= void glIndexd(double) = glIndexd
//= void glIndexdv(ptr) = glIndexdv
//= void glIndexf(float) = glIndexf
//= void glIndexfv(ptr) = glIndexfv
//= void glIndexi(i32) = glIndexi
//= void glIndexiv(ptr) = glIndexiv
//= void glIndexs(s16) = glIndexs
//= void glIndexsv(ptr) = glIndexsv
//= void glIndexub(i8) = glIndexub
//= void glIndexubv(ptr) = glIndexubv
//= void glInitNames() = glInitNames
//= void glInsertEventMarkerEXT(i32, ptr) = glInsertEventMarkerEXT
//= void glInterleavedArrays(i32, i32, ptr) = glInterleavedArrays
//= i8 glIsBuffer(i32) = glIsBuffer
//= i8 glIsBufferARB(i32) = glIsBufferARB
//= i8 glIsEnabled(i32) = glIsEnabled
//= i8 glIsEnabledIndexedEXT(i32, i32) = glIsEnabledIndexedEXT
//= i8 glIsEnabledi(i32, i32) = glIsEnabledi
//= i8 glIsFenceAPPLE(i32) = glIsFenceAPPLE
//= i8 glIsFramebuffer(i32) = glIsFramebuffer
//= i8 glIsFramebufferEXT(i32) = glIsFramebufferEXT
//= i8 glIsList(i32) = glIsList
//= i8 glIsNamedStringARB(i32, ptr) = glIsNamedStringARB
//= i8 glIsProgram(i32) = glIsProgram
//= i8 glIsProgramARB(i32) = glIsProgramARB
//= i8 glIsProgramPipeline(i32) = glIsProgramPipeline
//= i8 glIsQuery(i32) = glIsQuery
//= i8 glIsQueryARB(i32) = glIsQueryARB
//= i8 glIsRenderbuffer(i32) = glIsRenderbuffer
//= i8 glIsRenderbufferEXT(i32) = glIsRenderbufferEXT
//= i8 glIsSampler(i32) = glIsSampler
//= i8 glIsShader(i32) = glIsShader
//= i8 glIsSync(ptr) = glIsSync
//= i8 glIsTexture(i32) = glIsTexture
//= i8 glIsTransformFeedback(i32) = glIsTransformFeedback
//= i8 glIsVertexArray(i32) = glIsVertexArray
//= i8 glIsVertexArrayAPPLE(i32) = glIsVertexArrayAPPLE
//= i8 glIsVertexAttribEnabledAPPLE(i32, i32) = glIsVertexAttribEnabledAPPLE
//= void glLabelObjectEXT(i32, i32, i32, ptr) = glLabelObjectEXT
//= void glLightModelf(i32, float) = glLightModelf
//= void glLightModelfv(i32, ptr) = glLightModelfv
//= void glLightModeli(i32, i32) = glLightModeli
//= void glLightModeliv(i32, ptr) = glLightModeliv
//= void glLightf(i32, i32, float) = glLightf
//= void glLightfv(i32, i32, ptr) = glLightfv
//= void glLighti(i32, i32, i32) = glLighti
//= void glLightiv(i32, i32, ptr) = glLightiv
//= void glLineStipple(i32, i16) = glLineStipple
//= void glLineWidth(float) = glLineWidth
//= void glLinkProgram(i32) = glLinkProgram
//= void glListBase(i32) = glListBase
//= void glLoadIdentity() = glLoadIdentity
//= void glLoadMatrixd(ptr) = glLoadMatrixd
//= void glLoadMatrixf(ptr) = glLoadMatrixf
//= void glLoadName(i32) = glLoadName
//= void glLoadTransposeMatrixd(ptr) = glLoadTransposeMatrixd
//= void glLoadTransposeMatrixdARB(ptr) = glLoadTransposeMatrixdARB
//= void glLoadTransposeMatrixf(ptr) = glLoadTransposeMatrixf
//= void glLoadTransposeMatrixfARB(ptr) = glLoadTransposeMatrixfARB
//= void glLogicOp(i32) = glLogicOp
//= void glMap1d(i32, double, double, i32, i32, ptr) = glMap1d
//= void glMap1f(i32, float, float, i32, i32, ptr) = glMap1f
//= void glMap2d(i32, double, double, i32, i32, double, double, i32, i32, ptr) = glMap2d
//= void glMap2f(i32, float, float, i32, i32, float, float, i32, i32, ptr) = glMap2f
//= ptr glMapBuffer(i32, i32) = glMapBuffer
//= ptr glMapBufferARB(i32, i32) = glMapBufferARB
//= ptr glMapBufferRange(i32, i64, i64, i32) = glMapBufferRange
//= void glMapGrid1d(i32, double, double) = glMapGrid1d
//= void glMapGrid1f(i32, float, float) = glMapGrid1f
//= void glMapGrid2d(i32, double, double, i32, double, double) = glMapGrid2d
//= void glMapGrid2f(i32, float, float, i32, float, float) = glMapGrid2f
//= void glMapVertexAttrib1dAPPLE(i32, i32, double, double, i32, i32, ptr) = glMapVertexAttrib1dAPPLE
//= void glMapVertexAttrib1fAPPLE(i32, i32, float, float, i32, i32, ptr) = glMapVertexAttrib1fAPPLE
//= void glMapVertexAttrib2dAPPLE(i32, i32, double, double, i32, i32, double, double, i32, i32, ptr) = glMapVertexAttrib2dAPPLE
//= void glMapVertexAttrib2fAPPLE(i32, i32, float, float, i32, i32, float, float, i32, i32, ptr) = glMapVertexAttrib2fAPPLE
//= void glMaterialf(i32, i32, float) = glMaterialf
//= void glMaterialfv(i32, i32, ptr) = glMaterialfv
//= void glMateriali(i32, i32, i32) = glMateriali
//= void glMaterialiv(i32, i32, ptr) = glMaterialiv
//= void glMatrixMode(i32) = glMatrixMode
//= void glMinSampleShading(float) = glMinSampleShading
//= void glMinSampleShadingARB(float) = glMinSampleShadingARB
//= void glMinmax(i32, i32, i8) = glMinmax
//= void glMultMatrixd(ptr) = glMultMatrixd
//= void glMultMatrixf(ptr) = glMultMatrixf
//= void glMultTransposeMatrixd(ptr) = glMultTransposeMatrixd
//= void glMultTransposeMatrixdARB(ptr) = glMultTransposeMatrixdARB
//= void glMultTransposeMatrixf(ptr) = glMultTransposeMatrixf
//= void glMultTransposeMatrixfARB(ptr) = glMultTransposeMatrixfARB
//= void glMultiDrawArrays(i32, ptr, ptr, i32) = glMultiDrawArrays
//= void glMultiDrawArraysEXT(i32, ptr, ptr, i32) = glMultiDrawArraysEXT
//= void glMultiDrawElementArrayAPPLE(i32, ptr, ptr, i32) = glMultiDrawElementArrayAPPLE
//= void glMultiDrawElements(i32, ptr, i32, ptr, i32) = glMultiDrawElements
//= void glMultiDrawElementsBaseVertex(i32, ptr, i32, ptr, i32, ptr) = glMultiDrawElementsBaseVertex
//= void glMultiDrawElementsEXT(i32, ptr, i32, ptr, i32) = glMultiDrawElementsEXT
//= void glMultiDrawRangeElementArrayAPPLE(i32, i32, i32, ptr, ptr, i32) = glMultiDrawRangeElementArrayAPPLE
//= void glMultiTexCoord1d(i32, double) = glMultiTexCoord1d
//= void glMultiTexCoord1dARB(i32, double) = glMultiTexCoord1dARB
//= void glMultiTexCoord1dv(i32, ptr) = glMultiTexCoord1dv
//= void glMultiTexCoord1dvARB(i32, ptr) = glMultiTexCoord1dvARB
//= void glMultiTexCoord1f(i32, float) = glMultiTexCoord1f
//= void glMultiTexCoord1fARB(i32, float) = glMultiTexCoord1fARB
//= void glMultiTexCoord1fv(i32, ptr) = glMultiTexCoord1fv
//= void glMultiTexCoord1fvARB(i32, ptr) = glMultiTexCoord1fvARB
//= void glMultiTexCoord1i(i32, i32) = glMultiTexCoord1i
//= void glMultiTexCoord1iARB(i32, i32) = glMultiTexCoord1iARB
//= void glMultiTexCoord1iv(i32, ptr) = glMultiTexCoord1iv
//= void glMultiTexCoord1ivARB(i32, ptr) = glMultiTexCoord1ivARB
//= void glMultiTexCoord1s(i32, s16) = glMultiTexCoord1s
//= void glMultiTexCoord1sARB(i32, s16) = glMultiTexCoord1sARB
//= void glMultiTexCoord1sv(i32, ptr) = glMultiTexCoord1sv
//= void glMultiTexCoord1svARB(i32, ptr) = glMultiTexCoord1svARB
//= void glMultiTexCoord2d(i32, double, double) = glMultiTexCoord2d
//= void glMultiTexCoord2dARB(i32, double, double) = glMultiTexCoord2dARB
//= void glMultiTexCoord2dv(i32, ptr) = glMultiTexCoord2dv
//= void glMultiTexCoord2dvARB(i32, ptr) = glMultiTexCoord2dvARB
//= void glMultiTexCoord2f(i32, float, float) = glMultiTexCoord2f
//= void glMultiTexCoord2fARB(i32, float, float) = glMultiTexCoord2fARB
//= void glMultiTexCoord2fv(i32, ptr) = glMultiTexCoord2fv
//= void glMultiTexCoord2fvARB(i32, ptr) = glMultiTexCoord2fvARB
//= void glMultiTexCoord2i(i32, i32, i32) = glMultiTexCoord2i
//= void glMultiTexCoord2iARB(i32, i32, i32) = glMultiTexCoord2iARB
//= void glMultiTexCoord2iv(i32, ptr) = glMultiTexCoord2iv
//= void glMultiTexCoord2ivARB(i32, ptr) = glMultiTexCoord2ivARB
//= void glMultiTexCoord2s(i32, s16, s16) = glMultiTexCoord2s
//= void glMultiTexCoord2sARB(i32, s16, s16) = glMultiTexCoord2sARB
//= void glMultiTexCoord2sv(i32, ptr) = glMultiTexCoord2sv
//= void glMultiTexCoord2svARB(i32, ptr) = glMultiTexCoord2svARB
//= void glMultiTexCoord3d(i32, double, double, double) = glMultiTexCoord3d
//= void glMultiTexCoord3dARB(i32, double, double, double) = glMultiTexCoord3dARB
//= void glMultiTexCoord3dv(i32, ptr) = glMultiTexCoord3dv
//= void glMultiTexCoord3dvARB(i32, ptr) = glMultiTexCoord3dvARB
//= void glMultiTexCoord3f(i32, float, float, float) = glMultiTexCoord3f
//= void glMultiTexCoord3fARB(i32, float, float, float) = glMultiTexCoord3fARB
//= void glMultiTexCoord3fv(i32, ptr) = glMultiTexCoord3fv
//= void glMultiTexCoord3fvARB(i32, ptr) = glMultiTexCoord3fvARB
//= void glMultiTexCoord3i(i32, i32, i32, i32) = glMultiTexCoord3i
//= void glMultiTexCoord3iARB(i32, i32, i32, i32) = glMultiTexCoord3iARB
//= void glMultiTexCoord3iv(i32, ptr) = glMultiTexCoord3iv
//= void glMultiTexCoord3ivARB(i32, ptr) = glMultiTexCoord3ivARB
//= void glMultiTexCoord3s(i32, s16, s16, s16) = glMultiTexCoord3s
//= void glMultiTexCoord3sARB(i32, s16, s16, s16) = glMultiTexCoord3sARB
//= void glMultiTexCoord3sv(i32, ptr) = glMultiTexCoord3sv
//= void glMultiTexCoord3svARB(i32, ptr) = glMultiTexCoord3svARB
//= void glMultiTexCoord4d(i32, double, double, double, double) = glMultiTexCoord4d
//= void glMultiTexCoord4dARB(i32, double, double, double, double) = glMultiTexCoord4dARB
//= void glMultiTexCoord4dv(i32, ptr) = glMultiTexCoord4dv
//= void glMultiTexCoord4dvARB(i32, ptr) = glMultiTexCoord4dvARB
//= void glMultiTexCoord4f(i32, float, float, float, float) = glMultiTexCoord4f
//= void glMultiTexCoord4fARB(i32, float, float, float, float) = glMultiTexCoord4fARB
//= void glMultiTexCoord4fv(i32, ptr) = glMultiTexCoord4fv
//= void glMultiTexCoord4fvARB(i32, ptr) = glMultiTexCoord4fvARB
//= void glMultiTexCoord4i(i32, i32, i32, i32, i32) = glMultiTexCoord4i
//= void glMultiTexCoord4iARB(i32, i32, i32, i32, i32) = glMultiTexCoord4iARB
//= void glMultiTexCoord4iv(i32, ptr) = glMultiTexCoord4iv
//= void glMultiTexCoord4ivARB(i32, ptr) = glMultiTexCoord4ivARB
//= void glMultiTexCoord4s(i32, s16, s16, s16, s16) = glMultiTexCoord4s
//= void glMultiTexCoord4sARB(i32, s16, s16, s16, s16) = glMultiTexCoord4sARB
//= void glMultiTexCoord4sv(i32, ptr) = glMultiTexCoord4sv
//= void glMultiTexCoord4svARB(i32, ptr) = glMultiTexCoord4svARB
//= void glNamedStringARB(i32, i32, ptr, i32, ptr) = glNamedStringARB
//= void glNewList(i32, i32) = glNewList
//= void glNormal3b(s8, s8, s8) = glNormal3b
//= void glNormal3bv(ptr) = glNormal3bv
//= void glNormal3d(double, double, double) = glNormal3d
//= void glNormal3dv(ptr) = glNormal3dv
//= void glNormal3f(float, float, float) = glNormal3f
//= void glNormal3fv(ptr) = glNormal3fv
//= void glNormal3i(i32, i32, i32) = glNormal3i
//= void glNormal3iv(ptr) = glNormal3iv
//= void glNormal3s(s16, s16, s16) = glNormal3s
//= void glNormal3sv(ptr) = glNormal3sv
//= void glNormalPointer(i32, i32, ptr) = glNormalPointer
//= i32 glObjectPurgeableAPPLE(i32, i32, i32) = glObjectPurgeableAPPLE
//= i32 glObjectUnpurgeableAPPLE(i32, i32, i32) = glObjectUnpurgeableAPPLE
//= void glOrtho(double, double, double, double, double, double) = glOrtho
//= void glPassThrough(float) = glPassThrough
//= void glPatchParameterfv(i32, ptr) = glPatchParameterfv
//= void glPatchParameteri(i32, i32) = glPatchParameteri
//= void glPauseTransformFeedback() = glPauseTransformFeedback
//= void glPixelMapfv(i32, i32, ptr) = glPixelMapfv
//= void glPixelMapuiv(i32, i32, ptr) = glPixelMapuiv
//= void glPixelMapusv(i32, i32, ptr) = glPixelMapusv
//= void glPixelStoref(i32, float) = glPixelStoref
//= void glPixelStorei(i32, i32) = glPixelStorei
//= void glPixelTransferf(i32, float) = glPixelTransferf
//= void glPixelTransferi(i32, i32) = glPixelTransferi
//= void glPixelZoom(float, float) = glPixelZoom
//= void glPointParameterf(i32, float) = glPointParameterf
//= void glPointParameterfARB(i32, float) = glPointParameterfARB
//= void glPointParameterfv(i32, ptr) = glPointParameterfv
//= void glPointParameterfvARB(i32, ptr) = glPointParameterfvARB
//= void glPointParameteri(i32, i32) = glPointParameteri
//= void glPointParameteriNV(i32, i32) = glPointParameteriNV
//= void glPointParameteriv(i32, ptr) = glPointParameteriv
//= void glPointParameterivNV(i32, ptr) = glPointParameterivNV
//= void glPointSize(float) = glPointSize
//= void glPointSizePointerAPPLE(i32, i32, ptr) = glPointSizePointerAPPLE
//= void glPolygonMode(i32, i32) = glPolygonMode
//= void glPolygonOffset(float, float) = glPolygonOffset
//= void glPolygonStipple(ptr) = glPolygonStipple
//= void glPopAttrib() = glPopAttrib
//= void glPopClientAttrib() = glPopClientAttrib
//= void glPopGroupMarkerEXT() = glPopGroupMarkerEXT
//= void glPopMatrix() = glPopMatrix
//= void glPopName() = glPopName
//= void glPrimitiveRestartIndex(i32) = glPrimitiveRestartIndex
//= void glPrioritizeTextures(i32, ptr, ptr) = glPrioritizeTextures
//= void glProgramBinary(i32, i32, ptr, i32) = glProgramBinary
//= void glProgramEnvParameter4dARB(i32, i32, double, double, double, double) = glProgramEnvParameter4dARB
//= void glProgramEnvParameter4dvARB(i32, i32, ptr) = glProgramEnvParameter4dvARB
//= void glProgramEnvParameter4fARB(i32, i32, float, float, float, float) = glProgramEnvParameter4fARB
//= void glProgramEnvParameter4fvARB(i32, i32, ptr) = glProgramEnvParameter4fvARB
//= void glProgramEnvParameters4fvEXT(i32, i32, i32, ptr) = glProgramEnvParameters4fvEXT
//= void glProgramLocalParameter4dARB(i32, i32, double, double, double, double) = glProgramLocalParameter4dARB
//= void glProgramLocalParameter4dvARB(i32, i32, ptr) = glProgramLocalParameter4dvARB
//= void glProgramLocalParameter4fARB(i32, i32, float, float, float, float) = glProgramLocalParameter4fARB
//= void glProgramLocalParameter4fvARB(i32, i32, ptr) = glProgramLocalParameter4fvARB
//= void glProgramLocalParameters4fvEXT(i32, i32, i32, ptr) = glProgramLocalParameters4fvEXT
//= void glProgramParameteri(i32, i32, i32) = glProgramParameteri
//= void glProgramParameteriEXT(i32, i32, i32) = glProgramParameteriEXT
//= void glProgramStringARB(i32, i32, i32, ptr) = glProgramStringARB
//= void glProgramUniform1d(i32, i32, double) = glProgramUniform1d
//= void glProgramUniform1dv(i32, i32, i32, ptr) = glProgramUniform1dv
//= void glProgramUniform1f(i32, i32, float) = glProgramUniform1f
//= void glProgramUniform1fv(i32, i32, i32, ptr) = glProgramUniform1fv
//= void glProgramUniform1i(i32, i32, i32) = glProgramUniform1i
//= void glProgramUniform1iv(i32, i32, i32, ptr) = glProgramUniform1iv
//= void glProgramUniform1ui(i32, i32, i32) = glProgramUniform1ui
//= void glProgramUniform1uiv(i32, i32, i32, ptr) = glProgramUniform1uiv
//= void glProgramUniform2d(i32, i32, double, double) = glProgramUniform2d
//= void glProgramUniform2dv(i32, i32, i32, ptr) = glProgramUniform2dv
//= void glProgramUniform2f(i32, i32, float, float) = glProgramUniform2f
//= void glProgramUniform2fv(i32, i32, i32, ptr) = glProgramUniform2fv
//= void glProgramUniform2i(i32, i32, i32, i32) = glProgramUniform2i
//= void glProgramUniform2iv(i32, i32, i32, ptr) = glProgramUniform2iv
//= void glProgramUniform2ui(i32, i32, i32, i32) = glProgramUniform2ui
//= void glProgramUniform2uiv(i32, i32, i32, ptr) = glProgramUniform2uiv
//= void glProgramUniform3d(i32, i32, double, double, double) = glProgramUniform3d
//= void glProgramUniform3dv(i32, i32, i32, ptr) = glProgramUniform3dv
//= void glProgramUniform3f(i32, i32, float, float, float) = glProgramUniform3f
//= void glProgramUniform3fv(i32, i32, i32, ptr) = glProgramUniform3fv
//= void glProgramUniform3i(i32, i32, i32, i32, i32) = glProgramUniform3i
//= void glProgramUniform3iv(i32, i32, i32, ptr) = glProgramUniform3iv
//= void glProgramUniform3ui(i32, i32, i32, i32, i32) = glProgramUniform3ui
//= void glProgramUniform3uiv(i32, i32, i32, ptr) = glProgramUniform3uiv
//= void glProgramUniform4d(i32, i32, double, double, double, double) = glProgramUniform4d
//= void glProgramUniform4dv(i32, i32, i32, ptr) = glProgramUniform4dv
//= void glProgramUniform4f(i32, i32, float, float, float, float) = glProgramUniform4f
//= void glProgramUniform4fv(i32, i32, i32, ptr) = glProgramUniform4fv
//= void glProgramUniform4i(i32, i32, i32, i32, i32, i32) = glProgramUniform4i
//= void glProgramUniform4iv(i32, i32, i32, ptr) = glProgramUniform4iv
//= void glProgramUniform4ui(i32, i32, i32, i32, i32, i32) = glProgramUniform4ui
//= void glProgramUniform4uiv(i32, i32, i32, ptr) = glProgramUniform4uiv
//= void glProgramUniformMatrix2dv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix2dv
//= void glProgramUniformMatrix2fv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix2fv
//= void glProgramUniformMatrix2x3dv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix2x3dv
//= void glProgramUniformMatrix2x3fv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix2x3fv
//= void glProgramUniformMatrix2x4dv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix2x4dv
//= void glProgramUniformMatrix2x4fv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix2x4fv
//= void glProgramUniformMatrix3dv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix3dv
//= void glProgramUniformMatrix3fv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix3fv
//= void glProgramUniformMatrix3x2dv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix3x2dv
//= void glProgramUniformMatrix3x2fv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix3x2fv
//= void glProgramUniformMatrix3x4dv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix3x4dv
//= void glProgramUniformMatrix3x4fv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix3x4fv
//= void glProgramUniformMatrix4dv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix4dv
//= void glProgramUniformMatrix4fv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix4fv
//= void glProgramUniformMatrix4x2dv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix4x2dv
//= void glProgramUniformMatrix4x2fv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix4x2fv
//= void glProgramUniformMatrix4x3dv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix4x3dv
//= void glProgramUniformMatrix4x3fv(i32, i32, i32, i8, ptr) = glProgramUniformMatrix4x3fv
//= void glProvokingVertex(i32) = glProvokingVertex
//= void glProvokingVertexEXT(i32) = glProvokingVertexEXT
//= void glPushAttrib(i32) = glPushAttrib
//= void glPushClientAttrib(i32) = glPushClientAttrib
//= void glPushGroupMarkerEXT(i32, ptr) = glPushGroupMarkerEXT
//= void glPushMatrix() = glPushMatrix
//= void glPushName(i32) = glPushName
//= void glQueryCounter(i32, i32) = glQueryCounter
//= void glRasterPos2d(double, double) = glRasterPos2d
//= void glRasterPos2dv(ptr) = glRasterPos2dv
//= void glRasterPos2f(float, float) = glRasterPos2f
//= void glRasterPos2fv(ptr) = glRasterPos2fv
//= void glRasterPos2i(i32, i32) = glRasterPos2i
//= void glRasterPos2iv(ptr) = glRasterPos2iv
//= void glRasterPos2s(s16, s16) = glRasterPos2s
//= void glRasterPos2sv(ptr) = glRasterPos2sv
//= void glRasterPos3d(double, double, double) = glRasterPos3d
//= void glRasterPos3dv(ptr) = glRasterPos3dv
//= void glRasterPos3f(float, float, float) = glRasterPos3f
//= void glRasterPos3fv(ptr) = glRasterPos3fv
//= void glRasterPos3i(i32, i32, i32) = glRasterPos3i
//= void glRasterPos3iv(ptr) = glRasterPos3iv
//= void glRasterPos3s(s16, s16, s16) = glRasterPos3s
//= void glRasterPos3sv(ptr) = glRasterPos3sv
//= void glRasterPos4d(double, double, double, double) = glRasterPos4d
//= void glRasterPos4dv(ptr) = glRasterPos4dv
//= void glRasterPos4f(float, float, float, float) = glRasterPos4f
//= void glRasterPos4fv(ptr) = glRasterPos4fv
//= void glRasterPos4i(i32, i32, i32, i32) = glRasterPos4i
//= void glRasterPos4iv(ptr) = glRasterPos4iv
//= void glRasterPos4s(s16, s16, s16, s16) = glRasterPos4s
//= void glRasterPos4sv(ptr) = glRasterPos4sv
//= void glReadBuffer(i32) = glReadBuffer
//= void glReadPixels(i32, i32, i32, i32, i32, i32, ptr) = glReadPixels
//= void glRectd(double, double, double, double) = glRectd
//= void glRectdv(ptr, ptr) = glRectdv
//= void glRectf(float, float, float, float) = glRectf
//= void glRectfv(ptr, ptr) = glRectfv
//= void glRecti(i32, i32, i32, i32) = glRecti
//= void glRectiv(ptr, ptr) = glRectiv
//= void glRects(s16, s16, s16, s16) = glRects
//= void glRectsv(ptr, ptr) = glRectsv
//= void glReleaseShaderCompiler() = glReleaseShaderCompiler
//= i32 glRenderMode(i32) = glRenderMode
//= void glRenderbufferStorage(i32, i32, i32, i32) = glRenderbufferStorage
//= void glRenderbufferStorageEXT(i32, i32, i32, i32) = glRenderbufferStorageEXT
//= void glRenderbufferStorageMultisample(i32, i32, i32, i32, i32) = glRenderbufferStorageMultisample
//= void glRenderbufferStorageMultisampleEXT(i32, i32, i32, i32, i32) = glRenderbufferStorageMultisampleEXT
//= void glResetHistogram(i32) = glResetHistogram
//= void glResetMinmax(i32) = glResetMinmax
//= void glResumeTransformFeedback() = glResumeTransformFeedback
//= void glRotated(double, double, double, double) = glRotated
//= void glRotatef(float, float, float, float) = glRotatef
//= void glSampleCoverage(float, i8) = glSampleCoverage
//= void glSampleCoverageARB(float, i8) = glSampleCoverageARB
//= void glSampleMaski(i32, i32) = glSampleMaski
//= void glSamplerParameterIiv(i32, i32, ptr) = glSamplerParameterIiv
//= void glSamplerParameterIuiv(i32, i32, ptr) = glSamplerParameterIuiv
//= void glSamplerParameterf(i32, i32, float) = glSamplerParameterf
//= void glSamplerParameterfv(i32, i32, ptr) = glSamplerParameterfv
//= void glSamplerParameteri(i32, i32, i32) = glSamplerParameteri
//= void glSamplerParameteriv(i32, i32, ptr) = glSamplerParameteriv
//= void glScaled(double, double, double) = glScaled
//= void glScalef(float, float, float) = glScalef
//= void glScissor(i32, i32, i32, i32) = glScissor
//= void glScissorArrayv(i32, i32, ptr) = glScissorArrayv
//= void glScissorIndexed(i32, i32, i32, i32, i32) = glScissorIndexed
//= void glScissorIndexedv(i32, ptr) = glScissorIndexedv
//= void glSecondaryColor3b(s8, s8, s8) = glSecondaryColor3b
//= void glSecondaryColor3bEXT(s8, s8, s8) = glSecondaryColor3bEXT
//= void glSecondaryColor3bv(ptr) = glSecondaryColor3bv
//= void glSecondaryColor3bvEXT(ptr) = glSecondaryColor3bvEXT
//= void glSecondaryColor3d(double, double, double) = glSecondaryColor3d
//= void glSecondaryColor3dEXT(double, double, double) = glSecondaryColor3dEXT
//= void glSecondaryColor3dv(ptr) = glSecondaryColor3dv
//= void glSecondaryColor3dvEXT(ptr) = glSecondaryColor3dvEXT
//= void glSecondaryColor3f(float, float, float) = glSecondaryColor3f
//= void glSecondaryColor3fEXT(float, float, float) = glSecondaryColor3fEXT
//= void glSecondaryColor3fv(ptr) = glSecondaryColor3fv
//= void glSecondaryColor3fvEXT(ptr) = glSecondaryColor3fvEXT
//= void glSecondaryColor3i(i32, i32, i32) = glSecondaryColor3i
//= void glSecondaryColor3iEXT(i32, i32, i32) = glSecondaryColor3iEXT
//= void glSecondaryColor3iv(ptr) = glSecondaryColor3iv
//= void glSecondaryColor3ivEXT(ptr) = glSecondaryColor3ivEXT
//= void glSecondaryColor3s(s16, s16, s16) = glSecondaryColor3s
//= void glSecondaryColor3sEXT(s16, s16, s16) = glSecondaryColor3sEXT
//= void glSecondaryColor3sv(ptr) = glSecondaryColor3sv
//= void glSecondaryColor3svEXT(ptr) = glSecondaryColor3svEXT
//= void glSecondaryColor3ub(i8, i8, i8) = glSecondaryColor3ub
//= void glSecondaryColor3ubEXT(i8, i8, i8) = glSecondaryColor3ubEXT
//= void glSecondaryColor3ubv(ptr) = glSecondaryColor3ubv
//= void glSecondaryColor3ubvEXT(ptr) = glSecondaryColor3ubvEXT
//= void glSecondaryColor3ui(i32, i32, i32) = glSecondaryColor3ui
//= void glSecondaryColor3uiEXT(i32, i32, i32) = glSecondaryColor3uiEXT
//= void glSecondaryColor3uiv(ptr) = glSecondaryColor3uiv
//= void glSecondaryColor3uivEXT(ptr) = glSecondaryColor3uivEXT
//= void glSecondaryColor3us(i16, i16, i16) = glSecondaryColor3us
//= void glSecondaryColor3usEXT(i16, i16, i16) = glSecondaryColor3usEXT
//= void glSecondaryColor3usv(ptr) = glSecondaryColor3usv
//= void glSecondaryColor3usvEXT(ptr) = glSecondaryColor3usvEXT
//= void glSecondaryColorPointer(i32, i32, i32, ptr) = glSecondaryColorPointer
//= void glSecondaryColorPointerEXT(i32, i32, i32, ptr) = glSecondaryColorPointerEXT
//= void glSelectBuffer(i32, ptr) = glSelectBuffer
//= void glSeparableFilter2D(i32, i32, i32, i32, i32, i32, ptr, ptr) = glSeparableFilter2D
//= void glSetFenceAPPLE(i32) = glSetFenceAPPLE
//= void glShadeModel(i32) = glShadeModel
//= void glShaderBinary(i32, ptr, i32, ptr, i32) = glShaderBinary
//= void glShaderSource(i32, i32, ptr, ptr) = glShaderSource
//= void glStencilFunc(i32, i32, i32) = glStencilFunc
//= void glStencilFuncSeparate(i32, i32, i32, i32) = glStencilFuncSeparate
//= void glStencilFuncSeparateATI(i32, i32, i32, i32) = glStencilFuncSeparateATI
//= void glStencilMask(i32) = glStencilMask
//= void glStencilMaskSeparate(i32, i32) = glStencilMaskSeparate
//= void glStencilOp(i32, i32, i32) = glStencilOp
//= void glStencilOpSeparate(i32, i32, i32, i32) = glStencilOpSeparate
//= void glStencilOpSeparateATI(i32, i32, i32, i32) = glStencilOpSeparateATI
//= void glSwapAPPLE() = glSwapAPPLE
//= i8 glTestFenceAPPLE(i32) = glTestFenceAPPLE
//= i8 glTestObjectAPPLE(i32, i32) = glTestObjectAPPLE
//= void glTexBuffer(i32, i32, i32) = glTexBuffer
//= void glTexCoord1d(double) = glTexCoord1d
//= void glTexCoord1dv(ptr) = glTexCoord1dv
//= void glTexCoord1f(float) = glTexCoord1f
//= void glTexCoord1fv(ptr) = glTexCoord1fv
//= void glTexCoord1i(i32) = glTexCoord1i
//= void glTexCoord1iv(ptr) = glTexCoord1iv
//= void glTexCoord1s(s16) = glTexCoord1s
//= void glTexCoord1sv(ptr) = glTexCoord1sv
//= void glTexCoord2d(double, double) = glTexCoord2d
//= void glTexCoord2dv(ptr) = glTexCoord2dv
//= void glTexCoord2f(float, float) = glTexCoord2f
//= void glTexCoord2fv(ptr) = glTexCoord2fv
//= void glTexCoord2i(i32, i32) = glTexCoord2i
//= void glTexCoord2iv(ptr) = glTexCoord2iv
//= void glTexCoord2s(s16, s16) = glTexCoord2s
//= void glTexCoord2sv(ptr) = glTexCoord2sv
//= void glTexCoord3d(double, double, double) = glTexCoord3d
//= void glTexCoord3dv(ptr) = glTexCoord3dv
//= void glTexCoord3f(float, float, float) = glTexCoord3f
//= void glTexCoord3fv(ptr) = glTexCoord3fv
//= void glTexCoord3i(i32, i32, i32) = glTexCoord3i
//= void glTexCoord3iv(ptr) = glTexCoord3iv
//= void glTexCoord3s(s16, s16, s16) = glTexCoord3s
//= void glTexCoord3sv(ptr) = glTexCoord3sv
//= void glTexCoord4d(double, double, double, double) = glTexCoord4d
//= void glTexCoord4dv(ptr) = glTexCoord4dv
//= void glTexCoord4f(float, float, float, float) = glTexCoord4f
//= void glTexCoord4fv(ptr) = glTexCoord4fv
//= void glTexCoord4i(i32, i32, i32, i32) = glTexCoord4i
//= void glTexCoord4iv(ptr) = glTexCoord4iv
//= void glTexCoord4s(s16, s16, s16, s16) = glTexCoord4s
//= void glTexCoord4sv(ptr) = glTexCoord4sv
//= void glTexCoordPointer(i32, i32, i32, ptr) = glTexCoordPointer
//= void glTexEnvf(i32, i32, float) = glTexEnvf
//= void glTexEnvfv(i32, i32, ptr) = glTexEnvfv
//= void glTexEnvi(i32, i32, i32) = glTexEnvi
//= void glTexEnviv(i32, i32, ptr) = glTexEnviv
//= void glTexGend(i32, i32, double) = glTexGend
//= void glTexGendv(i32, i32, ptr) = glTexGendv
//= void glTexGenf(i32, i32, float) = glTexGenf
//= void glTexGenfv(i32, i32, ptr) = glTexGenfv
//= void glTexGeni(i32, i32, i32) = glTexGeni
//= void glTexGeniv(i32, i32, ptr) = glTexGeniv
//= void glTexImage1D(i32, i32, i32, i32, i32, i32, i32, ptr) = glTexImage1D
//= void glTexImage2D(i32, i32, i32, i32, i32, i32, i32, i32, ptr) = glTexImage2D
//= void glTexImage2DMultisample(i32, i32, i32, i32, i32, i8) = glTexImage2DMultisample
//= void glTexImage3D(i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr) = glTexImage3D
//= void glTexImage3DMultisample(i32, i32, i32, i32, i32, i32, i8) = glTexImage3DMultisample
//= void glTexParameterIiv(i32, i32, ptr) = glTexParameterIiv
//= void glTexParameterIivEXT(i32, i32, ptr) = glTexParameterIivEXT
//= void glTexParameterIuiv(i32, i32, ptr) = glTexParameterIuiv
//= void glTexParameterIuivEXT(i32, i32, ptr) = glTexParameterIuivEXT
//= void glTexParameterf(i32, i32, float) = glTexParameterf
//= void glTexParameterfv(i32, i32, ptr) = glTexParameterfv
//= void glTexParameteri(i32, i32, i32) = glTexParameteri
//= void glTexParameteriv(i32, i32, ptr) = glTexParameteriv
//= void glTexStorage1D(i32, i32, i32, i32) = glTexStorage1D
//= void glTexStorage2D(i32, i32, i32, i32, i32) = glTexStorage2D
//= void glTexStorage3D(i32, i32, i32, i32, i32, i32) = glTexStorage3D
//= void glTexSubImage1D(i32, i32, i32, i32, i32, i32, ptr) = glTexSubImage1D
//= void glTexSubImage2D(i32, i32, i32, i32, i32, i32, i32, i32, ptr) = glTexSubImage2D
//= void glTexSubImage3D(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr) = glTexSubImage3D
//= void glTextureBarrierNV() = glTextureBarrierNV
//= void glTextureRangeAPPLE(i32, i32, ptr) = glTextureRangeAPPLE
//= void glTransformFeedbackVaryings(i32, i32, ptr, i32) = glTransformFeedbackVaryings
//= void glTransformFeedbackVaryingsEXT(i32, i32, ptr, i32) = glTransformFeedbackVaryingsEXT
//= void glTranslated(double, double, double) = glTranslated
//= void glTranslatef(float, float, float) = glTranslatef
//= void glUniform1d(i32, double) = glUniform1d
//= void glUniform1dv(i32, i32, ptr) = glUniform1dv
//= void glUniform1f(i32, float) = glUniform1f
//= void glUniform1fARB(i32, float) = glUniform1fARB
//= void glUniform1fv(i32, i32, ptr) = glUniform1fv
//= void glUniform1fvARB(i32, i32, ptr) = glUniform1fvARB
//= void glUniform1i(i32, i32) = glUniform1i
//= void glUniform1iARB(i32, i32) = glUniform1iARB
//= void glUniform1iv(i32, i32, ptr) = glUniform1iv
//= void glUniform1ivARB(i32, i32, ptr) = glUniform1ivARB
//= void glUniform1ui(i32, i32) = glUniform1ui
//= void glUniform1uiEXT(i32, i32) = glUniform1uiEXT
//= void glUniform1uiv(i32, i32, ptr) = glUniform1uiv
//= void glUniform1uivEXT(i32, i32, ptr) = glUniform1uivEXT
//= void glUniform2d(i32, double, double) = glUniform2d
//= void glUniform2dv(i32, i32, ptr) = glUniform2dv
//= void glUniform2f(i32, float, float) = glUniform2f
//= void glUniform2fARB(i32, float, float) = glUniform2fARB
//= void glUniform2fv(i32, i32, ptr) = glUniform2fv
//= void glUniform2fvARB(i32, i32, ptr) = glUniform2fvARB
//= void glUniform2i(i32, i32, i32) = glUniform2i
//= void glUniform2iARB(i32, i32, i32) = glUniform2iARB
//= void glUniform2iv(i32, i32, ptr) = glUniform2iv
//= void glUniform2ivARB(i32, i32, ptr) = glUniform2ivARB
//= void glUniform2ui(i32, i32, i32) = glUniform2ui
//= void glUniform2uiEXT(i32, i32, i32) = glUniform2uiEXT
//= void glUniform2uiv(i32, i32, ptr) = glUniform2uiv
//= void glUniform2uivEXT(i32, i32, ptr) = glUniform2uivEXT
//= void glUniform3d(i32, double, double, double) = glUniform3d
//= void glUniform3dv(i32, i32, ptr) = glUniform3dv
//= void glUniform3f(i32, float, float, float) = glUniform3f
//= void glUniform3fARB(i32, float, float, float) = glUniform3fARB
//= void glUniform3fv(i32, i32, ptr) = glUniform3fv
//= void glUniform3fvARB(i32, i32, ptr) = glUniform3fvARB
//= void glUniform3i(i32, i32, i32, i32) = glUniform3i
//= void glUniform3iARB(i32, i32, i32, i32) = glUniform3iARB
//= void glUniform3iv(i32, i32, ptr) = glUniform3iv
//= void glUniform3ivARB(i32, i32, ptr) = glUniform3ivARB
//= void glUniform3ui(i32, i32, i32, i32) = glUniform3ui
//= void glUniform3uiEXT(i32, i32, i32, i32) = glUniform3uiEXT
//= void glUniform3uiv(i32, i32, ptr) = glUniform3uiv
//= void glUniform3uivEXT(i32, i32, ptr) = glUniform3uivEXT
//= void glUniform4d(i32, double, double, double, double) = glUniform4d
//= void glUniform4dv(i32, i32, ptr) = glUniform4dv
//= void glUniform4f(i32, float, float, float, float) = glUniform4f
//= void glUniform4fARB(i32, float, float, float, float) = glUniform4fARB
//= void glUniform4fv(i32, i32, ptr) = glUniform4fv
//= void glUniform4fvARB(i32, i32, ptr) = glUniform4fvARB
//= void glUniform4i(i32, i32, i32, i32, i32) = glUniform4i
//= void glUniform4iARB(i32, i32, i32, i32, i32) = glUniform4iARB
//= void glUniform4iv(i32, i32, ptr) = glUniform4iv
//= void glUniform4ivARB(i32, i32, ptr) = glUniform4ivARB
//= void glUniform4ui(i32, i32, i32, i32, i32) = glUniform4ui
//= void glUniform4uiEXT(i32, i32, i32, i32, i32) = glUniform4uiEXT
//= void glUniform4uiv(i32, i32, ptr) = glUniform4uiv
//= void glUniform4uivEXT(i32, i32, ptr) = glUniform4uivEXT
//= void glUniformBlockBinding(i32, i32, i32) = glUniformBlockBinding
//= void glUniformBufferEXT(i32, i32, i32) = glUniformBufferEXT
//= void glUniformMatrix2dv(i32, i32, i8, ptr) = glUniformMatrix2dv
//= void glUniformMatrix2fv(i32, i32, i8, ptr) = glUniformMatrix2fv
//= void glUniformMatrix2fvARB(i32, i32, i8, ptr) = glUniformMatrix2fvARB
//= void glUniformMatrix2x3dv(i32, i32, i8, ptr) = glUniformMatrix2x3dv
//= void glUniformMatrix2x3fv(i32, i32, i8, ptr) = glUniformMatrix2x3fv
//= void glUniformMatrix2x4dv(i32, i32, i8, ptr) = glUniformMatrix2x4dv
//= void glUniformMatrix2x4fv(i32, i32, i8, ptr) = glUniformMatrix2x4fv
//= void glUniformMatrix3dv(i32, i32, i8, ptr) = glUniformMatrix3dv
//= void glUniformMatrix3fv(i32, i32, i8, ptr) = glUniformMatrix3fv
//= void glUniformMatrix3fvARB(i32, i32, i8, ptr) = glUniformMatrix3fvARB
//= void glUniformMatrix3x2dv(i32, i32, i8, ptr) = glUniformMatrix3x2dv
//= void glUniformMatrix3x2fv(i32, i32, i8, ptr) = glUniformMatrix3x2fv
//= void glUniformMatrix3x4dv(i32, i32, i8, ptr) = glUniformMatrix3x4dv
//= void glUniformMatrix3x4fv(i32, i32, i8, ptr) = glUniformMatrix3x4fv
//= void glUniformMatrix4dv(i32, i32, i8, ptr) = glUniformMatrix4dv
//= void glUniformMatrix4fv(i32, i32, i8, ptr) = glUniformMatrix4fv
//= void glUniformMatrix4fvARB(i32, i32, i8, ptr) = glUniformMatrix4fvARB
//= void glUniformMatrix4x2dv(i32, i32, i8, ptr) = glUniformMatrix4x2dv
//= void glUniformMatrix4x2fv(i32, i32, i8, ptr) = glUniformMatrix4x2fv
//= void glUniformMatrix4x3dv(i32, i32, i8, ptr) = glUniformMatrix4x3dv
//= void glUniformMatrix4x3fv(i32, i32, i8, ptr) = glUniformMatrix4x3fv
//= void glUniformSubroutinesuiv(i32, i32, ptr) = glUniformSubroutinesuiv
//= i8 glUnmapBuffer(i32) = glUnmapBuffer
//= i8 glUnmapBufferARB(i32) = glUnmapBufferARB
//= void glUseProgram(i32) = glUseProgram
//= void glUseProgramStages(i32, i32, i32) = glUseProgramStages
//= void glValidateProgram(i32) = glValidateProgram
//= void glValidateProgramPipeline(i32) = glValidateProgramPipeline
//= void glVertex2d(double, double) = glVertex2d
//= void glVertex2dv(ptr) = glVertex2dv
//= void glVertex2f(float, float) = glVertex2f
//= void glVertex2fv(ptr) = glVertex2fv
//= void glVertex2i(i32, i32) = glVertex2i
//= void glVertex2iv(ptr) = glVertex2iv
//= void glVertex2s(s16, s16) = glVertex2s
//= void glVertex2sv(ptr) = glVertex2sv
//= void glVertex3d(double, double, double) = glVertex3d
//= void glVertex3dv(ptr) = glVertex3dv
//= void glVertex3f(float, float, float) = glVertex3f
//= void glVertex3fv(ptr) = glVertex3fv
//= void glVertex3i(i32, i32, i32) = glVertex3i
//= void glVertex3iv(ptr) = glVertex3iv
//= void glVertex3s(s16, s16, s16) = glVertex3s
//= void glVertex3sv(ptr) = glVertex3sv
//= void glVertex4d(double, double, double, double) = glVertex4d
//= void glVertex4dv(ptr) = glVertex4dv
//= void glVertex4f(float, float, float, float) = glVertex4f
//= void glVertex4fv(ptr) = glVertex4fv
//= void glVertex4i(i32, i32, i32, i32) = glVertex4i
//= void glVertex4iv(ptr) = glVertex4iv
//= void glVertex4s(s16, s16, s16, s16) = glVertex4s
//= void glVertex4sv(ptr) = glVertex4sv
//= void glVertexArrayParameteriAPPLE(i32, i32) = glVertexArrayParameteriAPPLE
//= void glVertexArrayRangeAPPLE(i32, ptr) = glVertexArrayRangeAPPLE
//= void glVertexAttrib1d(i32, double) = glVertexAttrib1d
//= void glVertexAttrib1dARB(i32, double) = glVertexAttrib1dARB
//= void glVertexAttrib1dv(i32, ptr) = glVertexAttrib1dv
//= void glVertexAttrib1dvARB(i32, ptr) = glVertexAttrib1dvARB
//= void glVertexAttrib1f(i32, float) = glVertexAttrib1f
//= void glVertexAttrib1fARB(i32, float) = glVertexAttrib1fARB
//= void glVertexAttrib1fv(i32, ptr) = glVertexAttrib1fv
//= void glVertexAttrib1fvARB(i32, ptr) = glVertexAttrib1fvARB
//= void glVertexAttrib1s(i32, s16) = glVertexAttrib1s
//= void glVertexAttrib1sARB(i32, s16) = glVertexAttrib1sARB
//= void glVertexAttrib1sv(i32, ptr) = glVertexAttrib1sv
//= void glVertexAttrib1svARB(i32, ptr) = glVertexAttrib1svARB
//= void glVertexAttrib2d(i32, double, double) = glVertexAttrib2d
//= void glVertexAttrib2dARB(i32, double, double) = glVertexAttrib2dARB
//= void glVertexAttrib2dv(i32, ptr) = glVertexAttrib2dv
//= void glVertexAttrib2dvARB(i32, ptr) = glVertexAttrib2dvARB
//= void glVertexAttrib2f(i32, float, float) = glVertexAttrib2f
//= void glVertexAttrib2fARB(i32, float, float) = glVertexAttrib2fARB
//= void glVertexAttrib2fv(i32, ptr) = glVertexAttrib2fv
//= void glVertexAttrib2fvARB(i32, ptr) = glVertexAttrib2fvARB
//= void glVertexAttrib2s(i32, s16, s16) = glVertexAttrib2s
//= void glVertexAttrib2sARB(i32, s16, s16) = glVertexAttrib2sARB
//= void glVertexAttrib2sv(i32, ptr) = glVertexAttrib2sv
//= void glVertexAttrib2svARB(i32, ptr) = glVertexAttrib2svARB
//= void glVertexAttrib3d(i32, double, double, double) = glVertexAttrib3d
//= void glVertexAttrib3dARB(i32, double, double, double) = glVertexAttrib3dARB
//= void glVertexAttrib3dv(i32, ptr) = glVertexAttrib3dv
//= void glVertexAttrib3dvARB(i32, ptr) = glVertexAttrib3dvARB
//= void glVertexAttrib3f(i32, float, float, float) = glVertexAttrib3f
//= void glVertexAttrib3fARB(i32, float, float, float) = glVertexAttrib3fARB
//= void glVertexAttrib3fv(i32, ptr) = glVertexAttrib3fv
//= void glVertexAttrib3fvARB(i32, ptr) = glVertexAttrib3fvARB
//= void glVertexAttrib3s(i32, s16, s16, s16) = glVertexAttrib3s
//= void glVertexAttrib3sARB(i32, s16, s16, s16) = glVertexAttrib3sARB
//= void glVertexAttrib3sv(i32, ptr) = glVertexAttrib3sv
//= void glVertexAttrib3svARB(i32, ptr) = glVertexAttrib3svARB
//= void glVertexAttrib4Nbv(i32, ptr) = glVertexAttrib4Nbv
//= void glVertexAttrib4NbvARB(i32, ptr) = glVertexAttrib4NbvARB
//= void glVertexAttrib4Niv(i32, ptr) = glVertexAttrib4Niv
//= void glVertexAttrib4NivARB(i32, ptr) = glVertexAttrib4NivARB
//= void glVertexAttrib4Nsv(i32, ptr) = glVertexAttrib4Nsv
//= void glVertexAttrib4NsvARB(i32, ptr) = glVertexAttrib4NsvARB
//= void glVertexAttrib4Nub(i32, i8, i8, i8, i8) = glVertexAttrib4Nub
//= void glVertexAttrib4NubARB(i32, i8, i8, i8, i8) = glVertexAttrib4NubARB
//= void glVertexAttrib4Nubv(i32, ptr) = glVertexAttrib4Nubv
//= void glVertexAttrib4NubvARB(i32, ptr) = glVertexAttrib4NubvARB
//= void glVertexAttrib4Nuiv(i32, ptr) = glVertexAttrib4Nuiv
//= void glVertexAttrib4NuivARB(i32, ptr) = glVertexAttrib4NuivARB
//= void glVertexAttrib4Nusv(i32, ptr) = glVertexAttrib4Nusv
//= void glVertexAttrib4NusvARB(i32, ptr) = glVertexAttrib4NusvARB
//= void glVertexAttrib4bv(i32, ptr) = glVertexAttrib4bv
//= void glVertexAttrib4bvARB(i32, ptr) = glVertexAttrib4bvARB
//= void glVertexAttrib4d(i32, double, double, double, double) = glVertexAttrib4d
//= void glVertexAttrib4dARB(i32, double, double, double, double) = glVertexAttrib4dARB
//= void glVertexAttrib4dv(i32, ptr) = glVertexAttrib4dv
//= void glVertexAttrib4dvARB(i32, ptr) = glVertexAttrib4dvARB
//= void glVertexAttrib4f(i32, float, float, float, float) = glVertexAttrib4f
//= void glVertexAttrib4fARB(i32, float, float, float, float) = glVertexAttrib4fARB
//= void glVertexAttrib4fv(i32, ptr) = glVertexAttrib4fv
//= void glVertexAttrib4fvARB(i32, ptr) = glVertexAttrib4fvARB
//= void glVertexAttrib4iv(i32, ptr) = glVertexAttrib4iv
//= void glVertexAttrib4ivARB(i32, ptr) = glVertexAttrib4ivARB
//= void glVertexAttrib4s(i32, s16, s16, s16, s16) = glVertexAttrib4s
//= void glVertexAttrib4sARB(i32, s16, s16, s16, s16) = glVertexAttrib4sARB
//= void glVertexAttrib4sv(i32, ptr) = glVertexAttrib4sv
//= void glVertexAttrib4svARB(i32, ptr) = glVertexAttrib4svARB
//= void glVertexAttrib4ubv(i32, ptr) = glVertexAttrib4ubv
//= void glVertexAttrib4ubvARB(i32, ptr) = glVertexAttrib4ubvARB
//= void glVertexAttrib4uiv(i32, ptr) = glVertexAttrib4uiv
//= void glVertexAttrib4uivARB(i32, ptr) = glVertexAttrib4uivARB
//= void glVertexAttrib4usv(i32, ptr) = glVertexAttrib4usv
//= void glVertexAttrib4usvARB(i32, ptr) = glVertexAttrib4usvARB
//= void glVertexAttribDivisor(i32, i32) = glVertexAttribDivisor
//= void glVertexAttribDivisorARB(i32, i32) = glVertexAttribDivisorARB
//= void glVertexAttribI1i(i32, i32) = glVertexAttribI1i
//= void glVertexAttribI1iEXT(i32, i32) = glVertexAttribI1iEXT
//= void glVertexAttribI1iv(i32, ptr) = glVertexAttribI1iv
//= void glVertexAttribI1ivEXT(i32, ptr) = glVertexAttribI1ivEXT
//= void glVertexAttribI1ui(i32, i32) = glVertexAttribI1ui
//= void glVertexAttribI1uiEXT(i32, i32) = glVertexAttribI1uiEXT
//= void glVertexAttribI1uiv(i32, ptr) = glVertexAttribI1uiv
//= void glVertexAttribI1uivEXT(i32, ptr) = glVertexAttribI1uivEXT
//= void glVertexAttribI2i(i32, i32, i32) = glVertexAttribI2i
//= void glVertexAttribI2iEXT(i32, i32, i32) = glVertexAttribI2iEXT
//= void glVertexAttribI2iv(i32, ptr) = glVertexAttribI2iv
//= void glVertexAttribI2ivEXT(i32, ptr) = glVertexAttribI2ivEXT
//= void glVertexAttribI2ui(i32, i32, i32) = glVertexAttribI2ui
//= void glVertexAttribI2uiEXT(i32, i32, i32) = glVertexAttribI2uiEXT
//= void glVertexAttribI2uiv(i32, ptr) = glVertexAttribI2uiv
//= void glVertexAttribI2uivEXT(i32, ptr) = glVertexAttribI2uivEXT
//= void glVertexAttribI3i(i32, i32, i32, i32) = glVertexAttribI3i
//= void glVertexAttribI3iEXT(i32, i32, i32, i32) = glVertexAttribI3iEXT
//= void glVertexAttribI3iv(i32, ptr) = glVertexAttribI3iv
//= void glVertexAttribI3ivEXT(i32, ptr) = glVertexAttribI3ivEXT
//= void glVertexAttribI3ui(i32, i32, i32, i32) = glVertexAttribI3ui
//= void glVertexAttribI3uiEXT(i32, i32, i32, i32) = glVertexAttribI3uiEXT
//= void glVertexAttribI3uiv(i32, ptr) = glVertexAttribI3uiv
//= void glVertexAttribI3uivEXT(i32, ptr) = glVertexAttribI3uivEXT
//= void glVertexAttribI4bv(i32, ptr) = glVertexAttribI4bv
//= void glVertexAttribI4bvEXT(i32, ptr) = glVertexAttribI4bvEXT
//= void glVertexAttribI4i(i32, i32, i32, i32, i32) = glVertexAttribI4i
//= void glVertexAttribI4iEXT(i32, i32, i32, i32, i32) = glVertexAttribI4iEXT
//= void glVertexAttribI4iv(i32, ptr) = glVertexAttribI4iv
//= void glVertexAttribI4ivEXT(i32, ptr) = glVertexAttribI4ivEXT
//= void glVertexAttribI4sv(i32, ptr) = glVertexAttribI4sv
//= void glVertexAttribI4svEXT(i32, ptr) = glVertexAttribI4svEXT
//= void glVertexAttribI4ubv(i32, ptr) = glVertexAttribI4ubv
//= void glVertexAttribI4ubvEXT(i32, ptr) = glVertexAttribI4ubvEXT
//= void glVertexAttribI4ui(i32, i32, i32, i32, i32) = glVertexAttribI4ui
//= void glVertexAttribI4uiEXT(i32, i32, i32, i32, i32) = glVertexAttribI4uiEXT
//= void glVertexAttribI4uiv(i32, ptr) = glVertexAttribI4uiv
//= void glVertexAttribI4uivEXT(i32, ptr) = glVertexAttribI4uivEXT
//= void glVertexAttribI4usv(i32, ptr) = glVertexAttribI4usv
//= void glVertexAttribI4usvEXT(i32, ptr) = glVertexAttribI4usvEXT
//= void glVertexAttribIPointer(i32, i32, i32, i32, ptr) = glVertexAttribIPointer
//= void glVertexAttribIPointerEXT(i32, i32, i32, i32, ptr) = glVertexAttribIPointerEXT
//= void glVertexAttribL1d(i32, double) = glVertexAttribL1d
//= void glVertexAttribL1dv(i32, ptr) = glVertexAttribL1dv
//= void glVertexAttribL2d(i32, double, double) = glVertexAttribL2d
//= void glVertexAttribL2dv(i32, ptr) = glVertexAttribL2dv
//= void glVertexAttribL3d(i32, double, double, double) = glVertexAttribL3d
//= void glVertexAttribL3dv(i32, ptr) = glVertexAttribL3dv
//= void glVertexAttribL4d(i32, double, double, double, double) = glVertexAttribL4d
//= void glVertexAttribL4dv(i32, ptr) = glVertexAttribL4dv
//= void glVertexAttribLPointer(i32, i32, i32, i32, ptr) = glVertexAttribLPointer
//= void glVertexAttribP1ui(i32, i32, i8, i32) = glVertexAttribP1ui
//= void glVertexAttribP1uiv(i32, i32, i8, ptr) = glVertexAttribP1uiv
//= void glVertexAttribP2ui(i32, i32, i8, i32) = glVertexAttribP2ui
//= void glVertexAttribP2uiv(i32, i32, i8, ptr) = glVertexAttribP2uiv
//= void glVertexAttribP3ui(i32, i32, i8, i32) = glVertexAttribP3ui
//= void glVertexAttribP3uiv(i32, i32, i8, ptr) = glVertexAttribP3uiv
//= void glVertexAttribP4ui(i32, i32, i8, i32) = glVertexAttribP4ui
//= void glVertexAttribP4uiv(i32, i32, i8, ptr) = glVertexAttribP4uiv
//= void glVertexAttribPointer(i32, i32, i32, i8, i32, ptr) = glVertexAttribPointer
//= void glVertexAttribPointerARB(i32, i32, i32, i8, i32, ptr) = glVertexAttribPointerARB
//= void glVertexBlendARB(i32) = glVertexBlendARB
//= void glVertexPointSizefAPPLE(float) = glVertexPointSizefAPPLE
//= void glVertexPointer(i32, i32, i32, ptr) = glVertexPointer
//= void glViewport(i32, i32, i32, i32) = glViewport
//= void glViewportArrayv(i32, i32, ptr) = glViewportArrayv
//= void glViewportIndexedf(i32, float, float, float, float) = glViewportIndexedf
//= void glViewportIndexedfv(i32, ptr) = glViewportIndexedfv
//= void glWaitSync(ptr, i32, i64) = glWaitSync
//= void glWeightPointerARB(i32, i32, i32, ptr) = glWeightPointerARB
//= void glWeightbvARB(i32, ptr) = glWeightbvARB
//= void glWeightdvARB(i32, ptr) = glWeightdvARB
//= void glWeightfvARB(i32, ptr) = glWeightfvARB
//= void glWeightivARB(i32, ptr) = glWeightivARB
//= void glWeightsvARB(i32, ptr) = glWeightsvARB
//= void glWeightubvARB(i32, ptr) = glWeightubvARB
//= void glWeightuivARB(i32, ptr) = glWeightuivARB
//= void glWeightusvARB(i32, ptr) = glWeightusvARB
//= void glWindowPos2d(double, double) = glWindowPos2d
//= void glWindowPos2dARB(double, double) = glWindowPos2dARB
//= void glWindowPos2dv(ptr) = glWindowPos2dv
//= void glWindowPos2dvARB(ptr) = glWindowPos2dvARB
//= void glWindowPos2f(float, float) = glWindowPos2f
//= void glWindowPos2fARB(float, float) = glWindowPos2fARB
//= void glWindowPos2fv(ptr) = glWindowPos2fv
//= void glWindowPos2fvARB(ptr) = glWindowPos2fvARB
//= void glWindowPos2i(i32, i32) = glWindowPos2i
//= void glWindowPos2iARB(i32, i32) = glWindowPos2iARB
//= void glWindowPos2iv(ptr) = glWindowPos2iv
//= void glWindowPos2ivARB(ptr) = glWindowPos2ivARB
//= void glWindowPos2s(s16, s16) = glWindowPos2s
//= void glWindowPos2sARB(s16, s16) = glWindowPos2sARB
//= void glWindowPos2sv(ptr) = glWindowPos2sv
//= void glWindowPos2svARB(ptr) = glWindowPos2svARB
//= void glWindowPos3d(double, double, double) = glWindowPos3d
//= void glWindowPos3dARB(double, double, double) = glWindowPos3dARB
//= void glWindowPos3dv(ptr) = glWindowPos3dv
//= void glWindowPos3dvARB(ptr) = glWindowPos3dvARB
//= void glWindowPos3f(float, float, float) = glWindowPos3f
//= void glWindowPos3fARB(float, float, float) = glWindowPos3fARB
//= void glWindowPos3fv(ptr) = glWindowPos3fv
//= void glWindowPos3fvARB(ptr) = glWindowPos3fvARB
//= void glWindowPos3i(i32, i32, i32) = glWindowPos3i
//= void glWindowPos3iARB(i32, i32, i32) = glWindowPos3iARB
//= void glWindowPos3iv(ptr) = glWindowPos3iv
//= void glWindowPos3ivARB(ptr) = glWindowPos3ivARB
//= void glWindowPos3s(s16, s16, s16) = glWindowPos3s
//= void glWindowPos3sARB(s16, s16, s16) = glWindowPos3sARB
//= void glWindowPos3sv(ptr) = glWindowPos3sv
//= void glWindowPos3svARB(ptr) = glWindowPos3svARB
//= void gluBeginCurve(ptr) = gluBeginCurve
//= void gluBeginPolygon(ptr) = gluBeginPolygon
//= void gluBeginSurface(ptr) = gluBeginSurface
//= void gluBeginTrim(ptr) = gluBeginTrim
//= i32 gluBuild1DMipmapLevels(i32, i32, i32, i32, i32, i32, i32, i32, ptr) = gluBuild1DMipmapLevels
//= i32 gluBuild1DMipmaps(i32, i32, i32, i32, i32, ptr) = gluBuild1DMipmaps
//= i32 gluBuild2DMipmapLevels(i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr) = gluBuild2DMipmapLevels
//= i32 gluBuild2DMipmaps(i32, i32, i32, i32, i32, i32, ptr) = gluBuild2DMipmaps
//= i32 gluBuild3DMipmapLevels(i32, i32, i32, i32, i32, i32, i32, i32, i32, i32, ptr) = gluBuild3DMipmapLevels
//= i32 gluBuild3DMipmaps(i32, i32, i32, i32, i32, i32, i32, ptr) = gluBuild3DMipmaps
//= i8 gluCheckExtension(ptr, ptr) = gluCheckExtension
//= void gluCylinder(ptr, double, double, double, i32, i32) = gluCylinder
//= void gluDeleteNurbsRenderer(ptr) = gluDeleteNurbsRenderer
//= void gluDeleteQuadric(ptr) = gluDeleteQuadric
//= void gluDeleteTess(ptr) = gluDeleteTess
//= void gluDisk(ptr, double, double, i32, i32) = gluDisk
//= void gluEndCurve(ptr) = gluEndCurve
//= void gluEndPolygon(ptr) = gluEndPolygon
//= void gluEndSurface(ptr) = gluEndSurface
//= void gluEndTrim(ptr) = gluEndTrim
//= ptr gluErrorString(i32) = gluErrorString
//= void gluGetNurbsProperty(ptr, i32, ptr) = gluGetNurbsProperty
//= ptr gluGetString(i32) = gluGetString
//= void gluGetTessProperty(ptr, i32, ptr) = gluGetTessProperty
//= void gluLoadSamplingMatrices(ptr, ptr, ptr, ptr) = gluLoadSamplingMatrices
//= void gluLookAt(double, double, double, double, double, double, double, double, double) = gluLookAt
//= ptr gluNewNurbsRenderer() = gluNewNurbsRenderer
//= ptr gluNewQuadric() = gluNewQuadric
//= ptr gluNewTess() = gluNewTess
//= void gluNextContour(ptr, i32) = gluNextContour
//= void gluNurbsCallback(ptr, i32, ptr) = gluNurbsCallback
//= void gluNurbsCallbackData(ptr, ptr) = gluNurbsCallbackData
//= void gluNurbsCallbackDataEXT(ptr, ptr) = gluNurbsCallbackDataEXT
//= void gluNurbsCurve(ptr, i32, ptr, i32, ptr, i32, i32) = gluNurbsCurve
//= void gluNurbsProperty(ptr, i32, float) = gluNurbsProperty
//= void gluNurbsSurface(ptr, i32, ptr, i32, ptr, i32, i32, ptr, i32, i32, i32) = gluNurbsSurface
//= void gluOrtho2D(double, double, double, double) = gluOrtho2D
//= void gluPartialDisk(ptr, double, double, i32, i32, double, double) = gluPartialDisk
//= void gluPerspective(double, double, double, double) = gluPerspective
//= void gluPickMatrix(double, double, double, double, ptr) = gluPickMatrix
//= i32 gluProject(double, double, double, ptr, ptr, ptr, ptr, ptr, ptr) = gluProject
//= void gluPwlCurve(ptr, i32, ptr, i32, i32) = gluPwlCurve
//= void gluQuadricCallback(ptr, i32, ptr) = gluQuadricCallback
//= void gluQuadricDrawStyle(ptr, i32) = gluQuadricDrawStyle
//= void gluQuadricNormals(ptr, i32) = gluQuadricNormals
//= void gluQuadricOrientation(ptr, i32) = gluQuadricOrientation
//= void gluQuadricTexture(ptr, i8) = gluQuadricTexture
//= i32 gluScaleImage(i32, i32, i32, i32, ptr, i32, i32, i32, ptr) = gluScaleImage
//= void gluSphere(ptr, double, i32, i32) = gluSphere
//= void gluTessBeginContour(ptr) = gluTessBeginContour
//= void gluTessBeginPolygon(ptr, ptr) = gluTessBeginPolygon
//= void gluTessCallback(ptr, i32, ptr) = gluTessCallback
//= void gluTessEndContour(ptr) = gluTessEndContour
//= void gluTessEndPolygon(ptr) = gluTessEndPolygon
//= void gluTessNormal(ptr, double, double, double) = gluTessNormal
//= void gluTessProperty(ptr, i32, double) = gluTessProperty
//= void gluTessVertex(ptr, ptr, ptr) = gluTessVertex
//= i32 gluUnProject(double, double, double, ptr, ptr, ptr, ptr, ptr, ptr) = gluUnProject
//= i32 gluUnProject4(double, double, double, double, ptr, ptr, ptr, double, double, ptr, ptr, ptr, ptr) = gluUnProject4

#define GL_SILENCE_DEPRECATION 1
#include "windows_api.h"
#import <OpenGL/gl3.h>

extern NSView *w_window_surface(handle window);
// The function of that name in the table of all of them, as GetProcAddress.
extern void *bl_function(const char *) __asm("_process.gl_function");

@interface LiftedContext : NSObject {
@public
    NSOpenGLContext *gl;
    handle dc;
    NSRect frame;
}
@end
@implementation LiftedContext
@end

static _Thread_local LiftedContext *current;

static LiftedContext *new_context(NSOpenGLPixelFormatAttribute profile, LiftedContext *share) {
    NSOpenGLPixelFormatAttribute attributes[] = {
        NSOpenGLPFAOpenGLProfile, profile,
        NSOpenGLPFAAccelerated, NSOpenGLPFADoubleBuffer,
        NSOpenGLPFAColorSize, 24, NSOpenGLPFAAlphaSize, 8, NSOpenGLPFADepthSize, 24, NSOpenGLPFAStencilSize, 8, 0,
    };
    NSOpenGLPixelFormat *format = [[NSOpenGLPixelFormat alloc] initWithAttributes:attributes];
    if (!format) return nil;
    LiftedContext *c = [LiftedContext new];
    c->gl = [[NSOpenGLContext alloc] initWithFormat:format shareContext:share ? share->gl : nil];
    [format release];
    return c->gl ? c : nil;
}

void *w_wglCreateContext(handle dc) {
    @autoreleasepool {
        return new_context(NSOpenGLProfileVersionLegacy, nil);
    }
}
// Attributes: 0x2091 is the major version, 0x9126 the profile, of which 2 is
// compatibility.
void *w_wglCreateContextAttribsARB(handle dc, void *share, const int *attributes) {
    int major = 1, profile = 1;
    for (const int *a = attributes; a && *a; a += 2) {
        if (a[0] == 0x2091) major = a[1];
        if (a[0] == 0x9126) profile = a[1];
    }
    @autoreleasepool {
        NSOpenGLPixelFormatAttribute p = major < 3 || profile == 2 ? NSOpenGLProfileVersionLegacy
                                         : major == 3           ? NSOpenGLProfileVersion3_2Core
                                                                : NSOpenGLProfileVersion4_1Core;
        LiftedContext *c = major > 4 || (major == 4 && profile == 2) ? nil : new_context(p, share);
        if (!c) bl_error(0x2095);
        return c;
    }
}
int w_wglDeleteContext(LiftedContext *c) {
    if (!c) return 0;
    if (c == current) {
        [NSOpenGLContext clearCurrentContext];
        current = nil;
    }
    [c->gl clearDrawable];
    [c->gl release];
    [c release];
    return 1;
}

// The view that covers the window's client area, sized as it is now.
static void follow(LiftedContext *c) {
    struct dc *d = object_of(c->dc, DC);
    NSView *view = d ? w_window_surface(d->window) : nil;
    if (!view) return;
    if (c->gl.view != view) {
        c->gl.view = view;
        c->frame = view.frame;
        [c->gl update];
    } else if (!NSEqualRects(c->frame, view.frame)) {
        c->frame = view.frame;
        [c->gl update];
    }
}
int w_wglMakeCurrent(handle dc, LiftedContext *c) {
    @autoreleasepool {
        if (!c) {
            [NSOpenGLContext clearCurrentContext];
            current = nil;
            return 1;
        }
        struct dc *d = object_of(dc, DC);
        if (!d) {
            bl_error(6);
            return 0;
        }
        c->dc = new_dc(d->bitmap, d->origin, d->limits, d->window);
        current = c;
        [c->gl makeCurrentContext];
        follow(c);
        // The first size of the viewport is the window's.
        static bool sized;
        if (!sized && c->gl.view) {
            sized = true;
            NSSize s = [c->gl.view convertRectToBacking:c->gl.view.bounds].size;
            glViewport(0, 0, s.width, s.height);
        }
        return 1;
    }
}
void *w_wglGetCurrentContext(void) { return current; }
handle w_wglGetCurrentDC(void) { return current ? current->dc : 0; }

int w_SwapBuffers(handle dc) {
    if (!current) return 0;
    @autoreleasepool {
        follow(current);
        [current->gl flushBuffer];
        return 1;
    }
}
int w_wglSwapIntervalEXT(int interval) {
    GLint v = interval;
    [current->gl setValues:&v forParameter:NSOpenGLContextParameterSwapInterval];
    return current != nil;
}
const char *w_wglGetExtensionsStringARB(handle dc) { return "WGL_ARB_create_context WGL_ARB_create_context_profile WGL_EXT_swap_control WGL_ARB_extensions_string"; }
void *w_wglGetProcAddress(const char *name) { return bl_function(name); }

// A description of the one format there is: 32 bits, two buffers, 24 of depth
// and 8 of stencil.
struct format { uint16_t size, version; uint32_t flags; uint8_t type, color, bits[13], accum[4], depth, stencil, rest[18]; };
int w_DescribePixelFormat(handle dc, int number, uint32_t size, struct format *to) {
    if (to && size >= sizeof *to) {
        memset(to, 0, sizeof *to);
        to->size = sizeof *to, to->version = 1, to->flags = 0x25;
        to->color = 32, to->bits[0] = 8, to->bits[2] = 8, to->bits[4] = 8, to->bits[6] = 8;
        to->depth = 24, to->stencil = 8;
    }
    return 1;
}
