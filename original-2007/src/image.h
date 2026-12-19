/*
SlimeWar an Ataxx Clone
Copyright (C) 2006 Michael Levin

This program is free software; you can redistribute it and/or
modify it under the terms of the GNU General Public License
as published by the Free Software Foundation; either version 2
of the License, or (at your option) any later version.

This program is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
GNU General Public License for more details.

You should have received a copy of the GNU General Public License
along with this program; if not, write to the Free Software
Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston, MA  02110-1301, USA.
*/

#ifndef IMAGE_H
#define IMAGE_H

Pos getmousepos();
void initpic();
void display_tile(Pos sel,int turn);
void display();
void animate(int turn,int* con,Pos from);
void setnames(char *p1,char *p2);
void printwhowon();
void printname(int turn);
void printinfo(int turn);
int display_menu(int time[2],int depth[2],Player c[2]);
void deinitpic();
void print_rules();
void global_sleep(int turn);
#endif
