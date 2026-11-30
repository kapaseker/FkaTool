package fkatool;

import android.app.Application;
import android.app.Instrumentation;
import android.content.Context;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.drawable.Drawable;
import android.os.Looper;
import android.os.UserHandle;
import android.util.Base64;

import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** 由 ADB 通过 app_process 临时运行，读取指定 Android 用户的应用清单和图标。 */
public final class AppInventory {
    private static final int ICON_SIZE = 48;
    private static final int NAME_BATCH_SIZE = 16;

    /** 参数依次为命令、Android 用户 ID，以及 icons 命令要查询的包名。 */
    public static void main(String[] args) throws Exception {
        PackageManager packages = contextForUser(Integer.parseInt(args[1])).getPackageManager();
        if ("list".equals(args[0])) {
            writeAppList(packages);
        } else if ("icons".equals(args[0])) {
            ByteArrayOutputStream frame = new ByteArrayOutputStream();
            DataOutputStream output = startFrame(frame, args.length - 2);
            for (int i = 2; i < args.length; i++) {
                writeBytes(output, icon(packages, args[i]));
            }
            sendFrame(frame);
        } else {
            throw new IllegalArgumentException("Unknown inventory request");
        }
    }

    private static void writeAppList(PackageManager packages) throws IOException {
        List<ApplicationInfo> apps = new ArrayList<>(packages.getInstalledApplications(0));
        // 名称批次沿用首帧的包名顺序，桌面端据此将名称与包名配对。
        Collections.sort(apps, (a, b) -> a.packageName.compareTo(b.packageName));
        ByteArrayOutputStream frame = new ByteArrayOutputStream();
        DataOutputStream output = startFrame(frame, apps.size());
        for (ApplicationInfo app : apps) {
            writeText(output, app.packageName);
        }
        // 首帧发出供后续名称关联的包名，然后再解析应用名。
        sendFrame(frame);

        for (int start = 0; start < apps.size(); start += NAME_BATCH_SIZE) {
            int end = Math.min(start + NAME_BATCH_SIZE, apps.size());
            output = startFrame(frame, end - start);
            for (int index = start; index < end; index++) {
                CharSequence label;
                try {
                    label = apps.get(index).loadLabel(packages);
                } catch (RuntimeException unavailable) {
                    label = null;
                }
                writeText(output, label == null ? "" : label.toString());
            }
            sendFrame(frame);
        }
    }

    // 每帧由 FKA1、条目数和若干长度前缀字段组成，整数使用大端编码。
    private static DataOutputStream startFrame(ByteArrayOutputStream frame, int count) throws IOException {
        frame.reset();
        DataOutputStream output = new DataOutputStream(frame);
        output.writeInt(0x464b4131); // FKA1
        output.writeInt(count);
        return output;
    }

    private static void sendFrame(ByteArrayOutputStream frame) {
        // 每帧编码为一行 Base64，避免 Windows ADB 的换行转换破坏二进制数据。
        System.out.println(Base64.encodeToString(frame.toByteArray(), Base64.NO_WRAP));
        System.out.flush();
    }

    private static Context contextForUser(int user)
            throws ReflectiveOperationException, PackageManager.NameNotFoundException {
        // app_process 没有常规的 Application，由 ActivityThread 提供系统 Context。
        Looper.prepareMainLooper();
        Class<?> activityThread = Class.forName("android.app.ActivityThread");
        Constructor<?> constructor = activityThread.getDeclaredConstructor();
        constructor.setAccessible(true);
        Object thread = constructor.newInstance();
        Field currentThread = activityThread.getDeclaredField("sCurrentActivityThread");
        currentThread.setAccessible(true);
        currentThread.set(null, thread);
        Field systemThread = activityThread.getDeclaredField("mSystemThread");
        systemThread.setAccessible(true);
        systemThread.setBoolean(thread, true);
        Context system = (Context) activityThread.getMethod("getSystemContext").invoke(thread);
        Context context = system;
        if (user != 0) {
            UserHandle handle = (UserHandle) UserHandle.class.getMethod("of", int.class).invoke(null, user);
            context = (Context) Context.class
                    .getMethod("createContextAsUser", UserHandle.class, int.class)
                    .invoke(system, handle, 0);
        }

        // 部分厂商的图标加载器会通过当前 Application 识别 ADB Shell 调用者。
        Context shell = context.createPackageContext("com.android.shell", 0);
        Field initialApplication = activityThread.getDeclaredField("mInitialApplication");
        initialApplication.setAccessible(true);
        initialApplication.set(thread, Instrumentation.newApplication(Application.class, shell));
        return shell;
    }

    private static byte[] icon(PackageManager packages, String name) {
        Bitmap bitmap = null;
        try {
            ApplicationInfo app = packages.getApplicationInfo(name, 0);
            if (app.icon == 0) {
                return new byte[0];
            }
            // 让 Android 解析应用声明的 Drawable，再统一渲染成小尺寸 PNG。
            Drawable icon = packages.getResourcesForApplication(app).getDrawable(app.icon, null);
            bitmap = Bitmap.createBitmap(ICON_SIZE, ICON_SIZE, Bitmap.Config.ARGB_8888);
            icon.setBounds(0, 0, ICON_SIZE, ICON_SIZE);
            icon.draw(new Canvas(bitmap));
            ByteArrayOutputStream png = new ByteArrayOutputStream();
            if (bitmap.compress(Bitmap.CompressFormat.PNG, 100, png)) {
                return png.toByteArray();
            }
        } catch (PackageManager.NameNotFoundException | RuntimeException unavailable) {
            // 应用可能在两次查询之间卸载，空结果由桌面端显示默认图标。
        } finally {
            if (bitmap != null) {
                bitmap.recycle();
            }
        }
        return new byte[0];
    }

    private static void writeText(DataOutputStream output, String value) throws IOException {
        writeBytes(output, value.getBytes(StandardCharsets.UTF_8));
    }

    private static void writeBytes(DataOutputStream output, byte[] value) throws IOException {
        output.writeInt(value.length);
        output.write(value);
    }
}
