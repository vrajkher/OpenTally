using System;
using System.Runtime.InteropServices;
public class REAWindow {
 public delegate bool EnumProc(IntPtr h,IntPtr p);
 [DllImport("user32")] static extern bool EnumWindows(EnumProc proc,IntPtr p);
 [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
 [DllImport("user32",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,System.Text.StringBuilder s,int n);
 [DllImport("user32")] public static extern bool GetClientRect(IntPtr h,[Out] int[] r);
 [DllImport("user32")] public static extern IntPtr SendMessageW(IntPtr h,int m,IntPtr w,IntPtr l);
 [DllImport("user32")] public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint flags);
 [DllImport("user32")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr ctx);
 public static int[] Size(IntPtr h){int[] r=new int[4];if(!GetClientRect(h,r))throw new Exception("GetClientRect failed");return r;}
 public static IntPtr Find(int id) {
  IntPtr found=IntPtr.Zero;
  EnumWindows((h,p)=>{uint pid;GetWindowThreadProcessId(h,out pid);
   if(pid==id){var s=new System.Text.StringBuilder(80);GetClassName(h,s,80);if(s.ToString()=="OpenTallyREA100000"){found=h;return false;}}
   return true;},IntPtr.Zero);
  return found;
 }
}