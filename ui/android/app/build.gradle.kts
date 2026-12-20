import java.io.File
import java.io.FileInputStream
import java.util.Properties

plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

// Release 签名：优先读 `ui/android/android-signing.properties`，其次读环境变量。
// 未配置任何密钥时，release 回退 debug 签名（可侧载、不可上架），与历史行为一致。
val signingPropsFile = rootProject.file("android-signing.properties")
val signingProps = Properties()
if (signingPropsFile.exists()) {
    signingProps.load(FileInputStream(signingPropsFile))
}

fun signingProp(key: String): String? =
    signingProps.getProperty(key) ?: System.getenv(key)

val keystorePath = signingProp("FF_KEYSTORE_FILE")
val storePassword = signingProp("FF_STORE_PASSWORD")
val keyAlias = signingProp("FF_KEY_ALIAS")
val keyPassword = signingProp("FF_KEY_PASSWORD")
val releaseConfigured = keystorePath != null && storePassword != null && keyAlias != null

android {
    namespace = "app.formatferry.formatferry"
    // 固定到 36：desktop_drop / file_picker 等插件的 AAR 元数据要求 compileSdk >= 34，
    // 而 flutter.compileSdkVersion 在部分 Flutter 版本上仍是 33，导致 CI 直接构建失败。
    compileSdk = 36
    // 与 CI / 文档里 cargo-ndk 使用的 NDK 保持一致，避免 Gradle 去下载另一个版本
    ndkVersion = "27.0.12077973"

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        applicationId = "app.formatferry.formatferry"
        minSdk = flutter.minSdkVersion
        targetSdk = 36
        // Uses the version code from pubspec.yaml. When using split APKs, 1000 * ABI_VERSION
        // is added automatically by Flutter. (https://developer.android.com/studio/build/configure-apk-splits#configure-APK-versions)
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    signingConfigs {
        if (releaseConfigured) {
            create("release") {
                storeFile = if (File(keystorePath!!).isAbsolute) {
                    File(keystorePath)
                } else {
                    rootProject.file(keystorePath)
                }
                storePassword = storePassword
                keyAlias = keyAlias
                keyPassword = keyPassword ?: storePassword
            }
        }
    }

    buildTypes {
        release {
            // 配置了 release 密钥就用正式签名；否则回退 debug 签名（见文件顶部说明）。
            signingConfig = if (releaseConfigured) {
                signingConfigs.getByName("release")
            } else {
                signingConfigs.getByName("debug")
            }
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}
