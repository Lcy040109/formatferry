allprojects {
    repositories {
        google()
        mavenCentral()
    }
}

val newBuildDir: Directory =
    rootProject.layout.buildDirectory
        .dir("../../build")
        .get()
rootProject.layout.buildDirectory.value(newBuildDir)

subprojects {
    val newSubprojectBuildDir: Directory = newBuildDir.dir(project.name)
    project.layout.buildDirectory.value(newSubprojectBuildDir)
}

// 部分插件（如 desktop_drop / file_picker）在自身 build.gradle 里把 compileSdk 写死成 33，
// 而新版 androidx（fragment 1.7.x 等）要求使用方 >= 34，Flutter 只打印警告不会自动抬高，
// 结果构建在 :<plugin>:checkReleaseAarMetadata 处直接失败。这里把所有 android 模块的
// compileSdk 统一抬到 36（与 app 的 compileSdk 保持一致）。
//
// 两个必须注意的点：
// 1. 必须排在下面的 evaluationDependsOn(":app") 之前注册。那一步会提前把 :app 评估掉，
//    之后再对已评估的工程调用 afterEvaluate 会直接抛
//    "Cannot run Project.afterEvaluate(Action) when the project is already evaluated"。
// 2. 用反射是为了同时兼容 AGP 8 的 compileSdkVersion(int) 与 AGP 9 的 compileSdk(int)。
fun Project.bumpAndroidCompileSdk(target: Int) {
    val androidExt = extensions.findByName("android") ?: return
    val applied = listOf("setCompileSdkVersion", "setCompileSdk").any { methodName ->
        val method = androidExt.javaClass.methods.firstOrNull {
            it.name == methodName &&
                it.parameterTypes.size == 1 &&
                (it.parameterTypes[0] == Integer.TYPE || it.parameterTypes[0] == Integer::class.java)
        } ?: return@any false
        runCatching { method.invoke(androidExt, target) }.isSuccess
    }
    if (!applied) {
        logger.warn(
            "FormatFerry: 未能把 ${project.path} 的 compileSdk 抬到 $target，" +
                "若该模块依赖新版 androidx 可能因 AAR 元数据要求更高 compileSdk 而失败",
        )
    }
}

subprojects {
    if (state.executed) {
        // 已被评估的工程改不动 compileSdk 了；目前只有 :app 会走到这里，而它本身就是 36。
        logger.info("FormatFerry: ${project.path} 已评估，跳过 compileSdk 提升")
    } else {
        afterEvaluate { bumpAndroidCompileSdk(36) }
    }
}

subprojects {
    project.evaluationDependsOn(":app")
}

tasks.register<Delete>("clean") {
    delete(rootProject.layout.buildDirectory)
}

