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
subprojects {
    project.evaluationDependsOn(":app")
}

// 部分插件（如 desktop_drop / file_picker）在自身 build.gradle 里把 compileSdk 写死成 33，
// 而新版 androidx（fragment 1.7.x 等）要求使用方 >= 34，Flutter 只会打印警告不会自动抬高，
// 结果构建在 :<plugin>:checkReleaseAarMetadata 处直接失败。这里在 app 评估完成后
// 把所有 android 模块的 compileSdk 统一抬到 36（与 app 的 compileSdk 保持一致）。
// 用反射是为了同时兼容 AGP 8（setCompileSdkVersion）与 AGP 9（setCompileSdk）。
subprojects {
    afterEvaluate {
        val androidExt = extensions.findByName("android") ?: return@afterEvaluate
        val targets = listOf(36, Integer.valueOf(36))
        for (arg in targets) {
            val ok = listOf("setCompileSdkVersion", "setCompileSdk").any { m ->
                runCatching {
                    androidExt.javaClass.getMethod(m, arg.javaClass).invoke(androidExt, arg)
                }.isSuccess
            }
            if (ok) break
        }
    }
}

tasks.register<Delete>("clean") {
    delete(rootProject.layout.buildDirectory)
}
