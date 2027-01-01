// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
    id("io.github.takahirom.roborazzi")
}

// The app and the Windows app share one version, set in core/Cargo.toml.
val appVersion = Regex("""(?m)^version\s*=\s*"([^"]+)"""").find(rootDir.resolve("../core/Cargo.toml").readText())!!.groupValues[1]
val (major, minor, patch) = appVersion.substringBefore('-').split('.').map(String::toInt)

// The release key stays outside the repository. Without key.properties a release build is signed with the debug key.
val keys = Properties().apply { rootDir.resolve("key.properties").takeIf { it.exists() }?.inputStream()?.use(::load) }

android {
    namespace = "app.tunray.android"
    buildToolsVersion = "37.0.0"
    compileSdk { version = release(37) { minorApiLevel = 2 } }

    defaultConfig {
        applicationId = "app.tunray.android"
        minSdk = 24
        targetSdk = 36
        versionCode = major * 10000 + minor * 100 + patch
        versionName = appVersion
        // Another page to look for new versions on, for testing an update without a release.
        buildConfigField("String", "RELEASES", "\"${providers.gradleProperty("tunrayReleases").getOrElse("https://github.com/Mahan-Imanian/tunray/releases")}\"")
    }
    // A small APK for each processor type, next to the one that runs on all of them. They share one version code, so
    // each can be updated to any other.
    splits {
        abi {
            isEnable = true
            reset()
            include("arm64-v8a", "armeabi-v7a", "x86_64", "x86")
            isUniversalApk = true
        }
    }
    signingConfigs {
        if (keys.isNotEmpty()) {
            create("release") {
                storeFile = file(keys.getProperty("storeFile"))
                storePassword = keys.getProperty("storePassword")
                keyAlias = keys.getProperty("keyAlias")
                keyPassword = keys.getProperty("keyPassword")
            }
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    // Xray runs as its own process, so it has to be a real file in the app's library folder.
    packaging {
        jniLibs {
            useLegacyPackaging = true
            // The engine checks Xray's hash, and stripping changes it. Gradle strips as soon as there's an NDK.
            keepDebugSymbols += "**/libxray.so"
        }
    }
    androidResources { generateLocaleConfig = false }
    testOptions {
        unitTests {
            isIncludeAndroidResources = true
            // ROBOLECTRIC_JARS points at a folder with the Android images, for machines that can't download them during a test.
            all { test -> System.getenv("ROBOLECTRIC_JARS")?.let { test.systemProperties("robolectric.offline" to "true", "robolectric.dependency.dir" to it) } }
        }
    }
    lint { abortOnError = true }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.activity:activity-compose:1.13.1")
    implementation("androidx.core:core-ktx:1.20.0")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.11.1")
    implementation("androidx.camera:camera-camera2:1.7.0")
    implementation("androidx.camera:camera-lifecycle:1.7.0")
    implementation("androidx.camera:camera-view:1.7.0")
    implementation("com.google.zxing:core:3.6.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0")

    testImplementation(platform("androidx.compose:compose-bom:2026.12.00"))
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.robolectric:robolectric:4.18.1")
    testImplementation("androidx.compose.ui:ui-test-junit4")
    testImplementation("io.github.takahirom.roborazzi:roborazzi:1.85.0")
    testImplementation("io.github.takahirom.roborazzi:roborazzi-compose:1.85.0")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
}
